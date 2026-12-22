//! Integration tests for the local coordination protocol (#753): dependency
//! validation, atomic fenced claims, readiness, and barrier receipts.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use do_harness_types::TaskState;

use crate::repo_coordination::readiness::BarrierEnv;
use crate::{
    DbError, FreshTransition, NewTask, active_claim, add_dependency, claim_task, get_task,
    insert_task_with_event, list_dependencies, recover_claim, release_task, remove_dependency,
    task_readiness, transition_with_coordination_guards, update_task_status_with_event,
};

fn new_task(title: &str) -> NewTask<'_> {
    NewTask {
        title,
        method: None,
        subtask_index: 0,
        precondition: None,
        parent_id: None,
    }
}

async fn add(conn: &libsql::Connection, title: &str) -> i64 {
    let (id, _) = insert_task_with_event(conn, &new_task(title))
        .await
        .unwrap();
    id
}

async fn mark_done(conn: &libsql::Connection, id: i64) {
    update_task_status_with_event(conn, id, TaskState::Done, &[])
        .await
        .unwrap();
}

fn env(revision: &str, policy: &str) -> BarrierEnv {
    BarrierEnv {
        revision: Some(revision.to_owned()),
        policy_fingerprint: policy.to_owned(),
    }
}

#[tokio::test(flavor = "current_thread")]
async fn dependency_edges_reject_self_missing_duplicate_and_cycle() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let a = add(&conn, "a").await;
    let b = add(&conn, "b").await;

    assert!(matches!(
        add_dependency(&conn, a, a, false).await.unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
    assert!(matches!(
        add_dependency(&conn, a, 999, false).await.unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
    add_dependency(&conn, a, b, false).await.unwrap();
    assert!(matches!(
        add_dependency(&conn, a, b, false).await.unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
    // b -> a would close the cycle a -> b -> a.
    assert!(matches!(
        add_dependency(&conn, b, a, false).await.unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
    let edges = list_dependencies(&conn).await.unwrap();
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].depends_on, b);
    assert!(!edges[0].barrier);
    remove_dependency(&conn, a, b).await.unwrap();
    assert_eq!(list_dependencies(&conn).await.unwrap().len(), 0);
    // Removing the same edge again reports it missing.
    assert!(matches!(
        remove_dependency(&conn, a, b).await.unwrap_err(),
        DbError::NotFound(_)
    ));
}

#[tokio::test(flavor = "current_thread")]
async fn dependency_edits_are_refused_after_a_claim() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let a = add(&conn, "a").await;
    let b = add(&conn, "b").await;
    claim_task(&conn, b, "worker-1", None, None).await.unwrap();
    assert!(matches!(
        add_dependency(&conn, a, b, false).await.unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
    // The same refusal applies to the claimed task as the gated endpoint.
    assert!(matches!(
        add_dependency(&conn, b, a, false).await.unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
}

#[tokio::test(flavor = "current_thread")]
async fn two_claims_yield_exactly_one_winner_and_independent_tasks_both_claim() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let a = add(&conn, "a").await;
    let b = add(&conn, "b").await;

    let winner = claim_task(&conn, a, "worker-1", Some("src/a/**"), None)
        .await
        .unwrap();
    assert_eq!(winner.fence, 1);
    let loser = claim_task(&conn, a, "worker-2", None, None)
        .await
        .unwrap_err();
    match loser {
        DbError::CoordinationGate { task_id, reason } => {
            assert_eq!(task_id, a);
            assert!(reason.contains("claimed"), "typed reason, got {reason}");
        }
        other => panic!("expected a typed coordination gate, got {other:?}"),
    }
    // No duplicate coordination state: the claim row is single and the event
    // log still holds exactly the two TaskAdded events.
    assert_eq!(
        crate::list_all_events(&conn).await.unwrap().len(),
        2,
        "no duplicate event from the refused claim"
    );

    // Independent eligible tasks can proceed when their declared scopes are
    // provably disjoint.
    claim_task(&conn, b, "worker-2", Some("src/b/**"), None)
        .await
        .unwrap();
    assert!(active_claim(&conn, b).await.unwrap().is_some());
}

#[tokio::test(flavor = "current_thread")]
async fn release_requires_the_matching_token_and_fencing_rejects_stale_writes() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let id = add(&conn, "t").await;

    let claim = claim_task(&conn, id, "worker-1", None, None).await.unwrap();
    assert!(matches!(
        release_task(&conn, id, "wrong-token").await.unwrap_err(),
        DbError::CoordinationGate { .. }
    ));
    release_task(&conn, id, &claim.claim_token).await.unwrap();
    // Releasing again is a typed refusal, not a silent no-op.
    assert!(matches!(
        release_task(&conn, id, &claim.claim_token)
            .await
            .unwrap_err(),
        DbError::CoordinationGate { .. }
    ));

    // A new claim mints a higher fence; the old token is stale forever.
    let reclaimed = claim_task(&conn, id, "worker-2", None, None).await.unwrap();
    assert_eq!(reclaimed.fence, 2);
    assert!(matches!(
        release_task(&conn, id, &claim.claim_token).await.unwrap_err(),
        DbError::CoordinationGate { task_id, reason }
        if task_id == id && reason.contains("stale_claim_token")
    ));
}

#[tokio::test(flavor = "current_thread")]
async fn explicit_recovery_invalidates_the_old_workers_token() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let id = add(&conn, "t").await;

    let abandoned = claim_task(&conn, id, "worker-1", None, None).await.unwrap();
    let recovered = recover_claim(&conn, id).await.unwrap();
    assert_eq!(recovered.fence, abandoned.fence);
    assert!(recovered.released_at.is_some());
    // Recovering a task with no active claim is refused.
    assert!(matches!(
        recover_claim(&conn, id).await.unwrap_err(),
        DbError::CoordinationGate { .. }
    ));

    let fresh = claim_task(&conn, id, "worker-2", None, None).await.unwrap();
    assert_eq!(fresh.fence, 2);
    // The abandoned worker's delayed completion is rejected with zero state
    // or audit change: the transition refuses before any write.
    let before_events = crate::list_all_events(&conn).await.unwrap().len();
    let result = transition_with_coordination_guards(
        &conn,
        id,
        FreshTransition::Complete,
        Some(&abandoned.claim_token),
        None,
        || {
            Ok((
                crate::FreshTaskInputs {
                    method: None,
                    subtask_index: 0,
                    policy_fingerprint: "policy".into(),
                    sensors: Vec::new(),
                },
                Vec::new(),
            ))
        },
    )
    .await;
    match result.unwrap_err() {
        DbError::CoordinationGate { task_id, reason } => {
            assert_eq!(task_id, id);
            assert!(reason.contains("claimed"), "got {reason}");
        }
        other => panic!("expected a typed coordination gate, got {other:?}"),
    }
    assert_eq!(
        get_task(&conn, id).await.unwrap().unwrap().status,
        TaskState::Pending,
        "no implicit task completion"
    );
    assert_eq!(
        crate::list_all_events(&conn).await.unwrap().len(),
        before_events,
        "no audit change from the rejected write"
    );

    // The legitimate owner completes with its own token.
    transition_with_coordination_guards(
        &conn,
        id,
        FreshTransition::Complete,
        Some(&fresh.claim_token),
        None,
        || {
            Ok((
                crate::FreshTaskInputs {
                    method: None,
                    subtask_index: 0,
                    policy_fingerprint: "policy".into(),
                    sensors: Vec::new(),
                },
                Vec::new(),
            ))
        },
    )
    .await
    .unwrap();
    assert_eq!(
        get_task(&conn, id).await.unwrap().unwrap().status,
        TaskState::Done
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_claimed_task_cannot_transition_without_the_matching_token() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let id = add(&conn, "t").await;
    let claim = claim_task(&conn, id, "worker-1", None, None).await.unwrap();

    for token in [None, Some("wrong-token")] {
        let result = transition_with_coordination_guards(
            &conn,
            id,
            FreshTransition::Complete,
            token,
            None,
            || {
                Ok((
                    crate::FreshTaskInputs {
                        method: None,
                        subtask_index: 0,
                        policy_fingerprint: "policy".into(),
                        sensors: Vec::new(),
                    },
                    Vec::new(),
                ))
            },
        )
        .await;
        let refused = result.is_err();
        assert!(
            refused || token.is_some(),
            "token {token:?} must not authorize the transition"
        );
        if refused {
            assert!(matches!(
                result.unwrap_err(),
                DbError::CoordinationGate { .. }
            ));
        } else {
            panic!("token {token:?} must not authorize the transition");
        }
    }
    transition_with_coordination_guards(
        &conn,
        id,
        FreshTransition::Complete,
        Some(&claim.claim_token),
        None,
        || {
            Ok((
                crate::FreshTaskInputs {
                    method: None,
                    subtask_index: 0,
                    policy_fingerprint: "policy".into(),
                    sensors: Vec::new(),
                },
                Vec::new(),
            ))
        },
    )
    .await
    .unwrap();
    // Completing the task released the claim in the same transaction: the
    // claim is no longer active and the token no longer authorizes anything.
    assert!(active_claim(&conn, id).await.unwrap().is_none());
    assert!(matches!(
        release_task(&conn, id, &claim.claim_token).await,
        Err(DbError::CoordinationGate { .. })
    ));
}

#[tokio::test(flavor = "current_thread")]
async fn unclaimed_tasks_keep_the_legacy_transition_flow() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let id = add(&conn, "t").await;
    transition_with_coordination_guards(&conn, id, FreshTransition::Complete, None, None, || {
        Ok((
            crate::FreshTaskInputs {
                method: None,
                subtask_index: 0,
                policy_fingerprint: "policy".into(),
                sensors: Vec::new(),
            },
            Vec::new(),
        ))
    })
    .await
    .unwrap();
    assert_eq!(
        get_task(&conn, id).await.unwrap().unwrap().status,
        TaskState::Done
    );
}

#[tokio::test(flavor = "current_thread")]
async fn readiness_refuses_open_failed_and_missing_dependencies_in_stable_order() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let gated = add(&conn, "gated").await;
    let open = add(&conn, "open").await;
    let failed = add(&conn, "failed").await;
    let done = add(&conn, "done").await;
    mark_done(&conn, done).await;
    update_task_status_with_event(&conn, failed, TaskState::Failed, &[])
        .await
        .unwrap();
    add_dependency(&conn, gated, open, false).await.unwrap();
    add_dependency(&conn, gated, failed, false).await.unwrap();
    add_dependency(&conn, gated, done, false).await.unwrap();

    let report = task_readiness(&conn, gated, None).await.unwrap();
    assert!(!report.ready);
    let codes: Vec<&str> = report
        .blockers
        .iter()
        .map(|blocker| blocker.code.as_str())
        .collect();
    // Dependencies are reported in ascending predecessor id order.
    assert_eq!(codes, ["dependency_open", "dependency_failed"]);

    mark_done(&conn, open).await;
    update_task_status_with_event(&conn, failed, TaskState::Pending, &[])
        .await
        .unwrap_err();
    let report = task_readiness(&conn, gated, None).await.unwrap();
    assert!(!report.ready);
    let ready_after_fail = report
        .blockers
        .iter()
        .filter(|blocker| blocker.code == "dependency_failed")
        .count();
    assert_eq!(ready_after_fail, 1, "a failed predecessor still blocks");

    let missing = task_readiness(&conn, 999, None).await.unwrap();
    assert!(!missing.ready);
    assert_eq!(missing.blockers[0].code, "missing_task");

    // A terminal task is never ready.
    let report = task_readiness(&conn, done, None).await.unwrap();
    assert!(!report.ready);
    assert_eq!(report.blockers[0].code, "terminal");

    // No dependencies: a fresh task is ready.
    let solo = add(&conn, "solo").await;
    assert!(task_readiness(&conn, solo, None).await.unwrap().ready);
}

#[tokio::test(flavor = "current_thread")]
async fn write_scopes_refuse_overlaps_and_unknown_scopes() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let a = add(&conn, "a").await;
    let b = add(&conn, "b").await;
    let c = add(&conn, "c").await;

    claim_task(&conn, a, "w1", Some("src/parser/**"), None)
        .await
        .unwrap();
    // Overlapping scope: refused.
    let err = claim_task(&conn, b, "w2", Some("src/parser/token.rs"), None)
        .await
        .unwrap_err();
    assert!(matches!(err, DbError::CoordinationGate { .. }));
    // Undeclared scope while another claim is active: refused (unknown).
    let err = claim_task(&conn, b, "w2", None, None).await.unwrap_err();
    assert!(matches!(err, DbError::CoordinationGate { .. }));
    // Provably disjoint scope: allowed.
    claim_task(&conn, c, "w3", Some("docs/**"), None)
        .await
        .unwrap();
    // With no other active claim, an undeclared scope is fine again.
    let d = add(&conn, "d").await;
    claim_task(&conn, d, "w4", Some("tests/**"), None)
        .await
        .unwrap();
    let mut rows = conn
        .query(
            "SELECT COUNT(*) FROM task_claims WHERE released_at IS NULL",
            libsql::params::Params::None,
        )
        .await
        .unwrap();
    let active: i64 = rows.next().await.unwrap().unwrap().get(0).unwrap();
    assert_eq!(active, 3, "a, c, and d hold active claims; b was refused");
}

#[tokio::test(flavor = "current_thread")]
async fn interrupted_claim_leaves_no_partial_state() {
    // A claim transaction that fails at the readiness recheck writes no row:
    // crash/restart safety is "all of the claim or none of it".
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let gated = add(&conn, "gated").await;
    let p1 = add(&conn, "p1").await;
    add_dependency(&conn, gated, p1, false).await.unwrap();

    let err = claim_task(&conn, gated, "w1", None, None)
        .await
        .unwrap_err();
    assert!(matches!(err, DbError::CoordinationGate { .. }));
    assert!(active_claim(&conn, gated).await.unwrap().is_none());
    assert!(
        crate::list_claims(&conn).await.unwrap().is_empty(),
        "the refused claim committed nothing"
    );
}

mod barrier_tests;
