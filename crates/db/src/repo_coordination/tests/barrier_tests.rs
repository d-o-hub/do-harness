//! Barrier receipt tests split from `tests.rs` to keep both files under the
//! 500-line ceiling.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use do_harness_types::{BarrierPredecessor, TaskState};

use crate::{
    DbError, FreshTransition, add_dependency, claim_task, get_task, record_barrier, task_readiness,
    transition_with_coordination_guards,
};

#[tokio::test(flavor = "current_thread")]
#[allow(clippy::too_many_lines)]
async fn barrier_receipts_are_bound_to_revision_policy_and_predecessors() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let gated = super::add(&conn, "gated").await;
    let p1 = super::add(&conn, "p1").await;
    add_dependency(&conn, gated, p1, true).await.unwrap();

    // A task with no barrier dependencies refuses a vacuous receipt.
    let other = super::add(&conn, "other").await;
    assert!(matches!(
        record_barrier(
            &conn,
            other,
            "r1",
            "policy",
            vec![BarrierPredecessor {
                task_id: p1,
                revision: "p1rev".into()
            }]
        )
        .await
        .unwrap_err(),
        DbError::CoordinationRefused(_)
    ));

    // Predecessor not done yet: combined work cannot be verified.
    assert!(matches!(
        record_barrier(
            &conn,
            gated,
            "r1",
            "policy",
            vec![BarrierPredecessor {
                task_id: p1,
                revision: "p1rev".into()
            }]
        )
        .await
        .unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
    let report = task_readiness(&conn, gated, Some(&super::env("r1", "policy")))
        .await
        .unwrap();
    assert!(!report.ready);

    super::mark_done(&conn, p1).await;
    // Wrong predecessor scope is rejected.
    assert!(matches!(
        record_barrier(
            &conn,
            gated,
            "r1",
            "policy",
            vec![BarrierPredecessor {
                task_id: gated,
                revision: "wrong".into()
            }]
        )
        .await
        .unwrap_err(),
        DbError::CoordinationRefused(_)
    ));

    record_barrier(
        &conn,
        gated,
        "r1",
        "policy",
        vec![BarrierPredecessor {
            task_id: p1,
            revision: "p1rev".into(),
        }],
    )
    .await
    .unwrap();
    assert!(
        task_readiness(&conn, gated, Some(&super::env("r1", "policy")))
            .await
            .unwrap()
            .ready
    );

    // Changing the integration base or the policy after green invalidates
    // readiness; an old receipt is never conflated with new evidence.
    for changed in [super::env("r2", "policy"), super::env("r1", "policy-2")] {
        let report = task_readiness(&conn, gated, Some(&changed)).await.unwrap();
        assert!(!report.ready, "changed env must invalidate: {changed:?}");
        assert_eq!(report.blockers[0].code, "barrier_stale");
    }
    // Without an env the barrier fails closed as unknown.
    let report = task_readiness(&conn, gated, None).await.unwrap();
    assert_eq!(report.blockers[0].code, "barrier_revision_unknown");

    // A dependent completion without fresh integrated evidence is refused.
    let claim = claim_task(
        &conn,
        gated,
        "worker",
        None,
        Some(&super::env("r1", "policy")),
    )
    .await
    .unwrap();
    let result = transition_with_coordination_guards(
        &conn,
        gated,
        FreshTransition::Complete,
        Some(&claim.claim_token),
        Some(&super::env("r2", "policy")),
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
        DbError::CoordinationGate { reason, .. } => {
            assert_eq!(reason, "barrier_stale");
        }
        other => panic!("expected barrier gate, got {other:?}"),
    }

    // Re-verify against the new base and complete.
    record_barrier(
        &conn,
        gated,
        "r2",
        "policy",
        vec![BarrierPredecessor {
            task_id: p1,
            revision: "p1rev".into(),
        }],
    )
    .await
    .unwrap();
    transition_with_coordination_guards(
        &conn,
        gated,
        FreshTransition::Complete,
        Some(&claim.claim_token),
        Some(&super::env("r2", "policy")),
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
        get_task(&conn, gated).await.unwrap().unwrap().status,
        TaskState::Done
    );
}

#[tokio::test(flavor = "current_thread")]
async fn an_individually_green_worker_is_insufficient_without_combined_evidence() {
    // Simulates the integration defect: both predecessors are individually
    // done and green, but no receipt binds their *combination* to a
    // verified integrated revision, so the dependent stays blocked.
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
    let gated = super::add(&conn, "gated").await;
    let p1 = super::add(&conn, "p1").await;
    let p2 = super::add(&conn, "p2").await;
    add_dependency(&conn, gated, p1, true).await.unwrap();
    add_dependency(&conn, gated, p2, true).await.unwrap();
    super::mark_done(&conn, p1).await;
    super::mark_done(&conn, p2).await;

    let report = task_readiness(&conn, gated, Some(&super::env("r1", "policy")))
        .await
        .unwrap();
    assert!(!report.ready);
    assert_eq!(report.blockers[0].code, "barrier_missing");

    // A receipt naming only one predecessor is wrong-scope evidence.
    assert!(matches!(
        record_barrier(
            &conn,
            gated,
            "r1",
            "policy",
            vec![BarrierPredecessor {
                task_id: p1,
                revision: "rev".into()
            }]
        )
        .await
        .unwrap_err(),
        DbError::CoordinationRefused(_)
    ));
}
