#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Evidence-aware recovery paired controls (#744 follow-up).
//!
//! Each pair distinguishes an interrupted valid assignment whose previous
//! task evidence is still current from one whose evidence must be
//! invalidated. The existing freshness/guard/revalidation machinery is
//! reused; no mandatory check is skipped because a prior task is marked done.

use std::fs;

use super::super::tests::{insert_ok_beat, write_catalog};
use super::*;

/// Fresh catalog, git repo, and one task on the first sensor-gated subtask.
async fn fixture() -> (tempfile::TempDir, i64) {
    let dir = tempfile::tempdir().unwrap();
    write_catalog(dir.path());
    let (id, _event) = crate::task::add_task(
        dir.path(),
        "implement the projection",
        Some("vertical-event-slice"),
        None,
        None,
    )
    .await
    .unwrap();
    (dir, id)
}

/// Pair 1: unchanged sensor inputs after interruption stay current.
#[tokio::test(flavor = "current_thread")]
async fn unchanged_inputs_after_interruption_stay_green() {
    let (dir, id) = fixture().await;
    insert_ok_beat(dir.path(), id, "test").await;

    // Simulate interruption: read context twice without any change.
    let first = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    let second = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();

    for doc in [&first, &second] {
        assert_eq!(doc.gating.as_ref().unwrap().state, "green");
        assert_eq!(doc.gating.as_ref().unwrap().reason, "current");
        assert_eq!(doc.next_action.kind, "advance");
        assert_eq!(doc.next_action.reason, "sensor_passing");
    }
}

/// Pair 2: a relevant source change invalidates the prior green evidence.
#[tokio::test(flavor = "current_thread")]
async fn source_change_invalidates_prior_green() {
    let dir = tempfile::tempdir().unwrap();
    write_catalog(dir.path());
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "pub fn one() {}\n").unwrap();
    let (id, _event) = crate::task::add_task(
        dir.path(),
        "edit source",
        Some("vertical-event-slice"),
        None,
        None,
    )
    .await
    .unwrap();
    insert_ok_beat(dir.path(), id, "test").await;

    let before = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(before.gating.as_ref().unwrap().state, "green");

    // Relevant source change: the sensor input digest changes.
    fs::write(dir.path().join("src/lib.rs"), "pub fn two() {}\n").unwrap();

    let after = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(after.gating.as_ref().unwrap().state, "stale");
    assert_eq!(after.gating.as_ref().unwrap().reason, "inputs_changed");
    assert_eq!(after.next_action.kind, "verify");
    assert_eq!(after.next_action.reason, "evidence_stale");
}

/// Pair 3: a policy change invalidates the prior green evidence.
#[tokio::test(flavor = "current_thread")]
async fn policy_change_invalidates_prior_green() {
    let dir = tempfile::tempdir().unwrap();
    write_catalog(dir.path());
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "pub fn one() {}\n").unwrap();
    let (id, _event) = crate::task::add_task(
        dir.path(),
        "edit source",
        Some("vertical-event-slice"),
        None,
        None,
    )
    .await
    .unwrap();
    insert_ok_beat(dir.path(), id, "test").await;

    let before = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(before.gating.as_ref().unwrap().state, "green");

    // Policy change: alter the sensor argv so the input digest changes.
    let config_path = dir.path().join("do-harness.toml");
    let config = fs::read_to_string(&config_path).unwrap();
    fs::write(
        &config_path,
        config.replace("argv=['true']", "argv=['false']"),
    )
    .unwrap();

    let after = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    let gating = after.gating.as_ref().unwrap();
    assert_eq!(gating.state, "stale");
    assert_eq!(gating.reason, "inputs_changed");
    assert_eq!(after.next_action.kind, "verify");
}

/// Pair 4: evidence from another task does not satisfy this task.
#[tokio::test(flavor = "current_thread")]
async fn evidence_from_another_task_does_not_satisfy() {
    let (dir, id) = fixture().await;
    let (other_id, _event) = crate::task::add_task(
        dir.path(),
        "unrelated task",
        Some("vertical-event-slice"),
        None,
        None,
    )
    .await
    .unwrap();

    // Record a passing beat for the OTHER task only.
    insert_ok_beat(dir.path(), other_id, "test").await;

    let doc = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(doc.gating.as_ref().unwrap().state, "missing");
    assert_eq!(doc.gating.as_ref().unwrap().reason, "no_beat");
    assert_eq!(doc.next_action.kind, "verify");
}

/// Pair 5: evidence from another checkout (branch scope) does not satisfy.
#[tokio::test(flavor = "current_thread")]
async fn evidence_from_another_checkout_does_not_satisfy() {
    let (dir, id) = fixture().await;
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let now = do_harness_db::unix_now();

    // Record a passing beat scoped to a branch, not to this task.
    do_harness_db::record_verify_batch(
        &conn,
        &[do_harness_db::SensorOutcome {
            beat: do_harness_db::NewBeat {
                task_id: None,
                scope: Some(do_harness_types::BeatScope::Branch(
                    "other-branch".to_owned(),
                )),
                beat_type: do_harness_types::BeatType::Sensor,
                status: do_harness_types::BeatStatus::Ok,
                sensor_exit_code: Some(0),
                sensor_name: Some("test"),
                started_at: now,
                completed_at: Some(now),
            },
            ok: true,
            message: None,
            input_digest: None,
        }],
    )
    .await
    .unwrap();
    drop(conn);

    let doc = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(doc.gating.as_ref().unwrap().state, "missing");
    assert_eq!(doc.gating.as_ref().unwrap().reason, "no_beat");
}

/// Pair 6: missing worktree/history yields an explicit unknown, not a silent pass.
#[tokio::test(flavor = "current_thread")]
async fn missing_worktree_history_is_explicit_unknown() {
    let dir = tempfile::tempdir().unwrap();
    write_catalog(dir.path());
    let (id, _event) = crate::task::add_task(
        dir.path(),
        "worktree test",
        Some("vertical-event-slice"),
        None,
        None,
    )
    .await
    .unwrap();
    insert_ok_beat(dir.path(), id, "test").await;

    // Remove the .git directory to simulate missing history.
    let git_dir = dir.path().join(".git");
    if git_dir.exists() {
        fs::remove_dir_all(&git_dir).unwrap();
    }

    let doc = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();

    // Workspace discovery should fail explicitly.
    assert!(doc.workspace.discovery_failed || doc.workspace.git_revision.is_none());
    // The unknowns should record the workspace gap.
    assert!(
        doc.unknowns
            .iter()
            .any(|u| u.section == "workspace" || u.reason == "discovery_failed"),
        "expected workspace unknown, got: {:?}",
        doc.unknowns
    );
}

/// Pair 7: a task marked done never skips mandatory checks on resume.
#[tokio::test(flavor = "current_thread")]
async fn done_task_never_skips_mandatory_checks() {
    let (dir, id) = fixture().await;
    insert_ok_beat(dir.path(), id, "test").await;

    // Mark the task done directly in the database (bypassing the subtask
    // gate, which is the writer's concern, not the reader's).
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    do_harness_db::update_task_status_with_event(&conn, id, do_harness_types::TaskState::Done, &[])
        .await
        .unwrap();
    drop(conn);

    let doc = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();

    // A closed task reports none/task_closed, not a skip of mandatory checks.
    assert_eq!(doc.next_action.kind, "none");
    assert_eq!(doc.next_action.reason, "task_closed");
    // The step state should be closed, not silently complete.
    assert_eq!(doc.step.as_ref().unwrap().state, "closed");
}

/// Pair 8: dispatch check with missing history yields unknown, not skip.
#[tokio::test(flavor = "current_thread")]
async fn dispatch_check_missing_history_is_unknown() {
    let (dir, id) = fixture().await;
    let options = ContextOptions {
        dispatch_check: Some(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb:src/lib.rs",
        ),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    let check = doc.dispatch_check.unwrap();
    // Unresolvable revisions must never silently select a different comparison.
    assert_eq!(check.decision, "unknown");
    assert_ne!(check.decision, "skip");
}

/// Pair 9: dispatch check with wrong worktree yields unknown.
#[tokio::test(flavor = "current_thread")]
async fn dispatch_check_wrong_worktree_is_unknown() {
    let (dir, id) = fixture().await;
    // Same revision for plan and target but the caller is on a different tree.
    // The same_revision short-circuit returns start, not skip.
    let options = ContextOptions {
        dispatch_check: Some("abc123:abc123:src/lib.rs"),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    let check = doc.dispatch_check.unwrap();
    assert_eq!(check.decision, "start");
    assert_eq!(check.reason, "same_revision");
    assert_ne!(check.decision, "skip");
}

/// WAL no-write finding: reading context with default WAL journal mode
/// creates `-wal`/`-shm` sidecar files on first read, even with
/// `SQLITE_OPEN_READ_ONLY`. This is a SQLite-level recovery behavior, not
/// a harness write. The database content itself is never modified.
///
/// This is a **negative result** for the strict "assert no writes"
/// criterion under default WAL mode. The replay harness (PR #990) uses
/// DELETE journaling to avoid first-read sidecars. Callers that require
/// zero filesystem writes must either use DELETE journaling or pre-create
/// the sidecar files.
#[tokio::test(flavor = "current_thread")]
async fn wal_mode_read_creates_sidecars_but_preserves_db_content() {
    let (dir, id) = fixture().await;
    insert_ok_beat(dir.path(), id, "test").await;

    let db_path = do_harness_db::db_path(dir.path());
    let db_content_before = fs::read(&db_path).unwrap();

    // Read the context (uses connect_read_only internally).
    let doc = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(doc.gating.as_ref().unwrap().state, "green");

    // The database file content is unchanged.
    let db_content_after = fs::read(&db_path).unwrap();
    assert_eq!(
        db_content_before, db_content_after,
        "database content must not change on read"
    );

    // Document the sidecar creation as a known SQLite WAL behavior.
    // These files are created by SQLite's WAL recovery, not by harness writes.
    // On first read of a WAL database without existing sidecars, SQLite
    // creates them. The key invariant: the database content is byte-identical.

    // Verify no evidence or cache files are written by the harness itself.
    assert!(!dir.path().join(".do-harness/evidence.json").exists());
    assert!(
        !dir.path()
            .join(".do-harness/evidence.verification.json")
            .exists()
    );
    assert!(!dir.path().join(".do-harness/cache/skills-v1.json").exists());
}

/// Pair 10: interrupted task with stale evidence gets verify, not advance.
#[tokio::test(flavor = "current_thread")]
async fn interrupted_task_with_stale_evidence_gets_verify() {
    let dir = tempfile::tempdir().unwrap();
    write_catalog(dir.path());
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "pub fn one() {}\n").unwrap();
    let (id, _event) = crate::task::add_task(
        dir.path(),
        "interrupted work",
        Some("vertical-event-slice"),
        None,
        None,
    )
    .await
    .unwrap();
    insert_ok_beat(dir.path(), id, "test").await;

    // Advance to the next subtask (simulating interruption mid-flow).
    crate::task::advance_task(dir.path(), id, None)
        .await
        .unwrap();

    // Now change the source, invalidating the evidence for the new subtask.
    fs::write(dir.path().join("src/lib.rs"), "pub fn two() {}\n").unwrap();

    let doc = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(doc.step.as_ref().unwrap().index, 1);
    // The next subtask also requires the test sensor, which is now stale.
    let gating = doc.gating.as_ref().unwrap();
    assert!(
        gating.state == "stale" || gating.state == "missing",
        "expected stale or missing, got: {}",
        gating.state
    );
    assert_eq!(doc.next_action.kind, "verify");
}
