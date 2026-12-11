#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::report::SensorResult;
use do_harness_types::{BeatScope, BeatStatus, BeatType};

#[tokio::test(flavor = "current_thread")]
async fn record_verify_persists_beats_and_signatures() {
    let dir = tempfile::tempdir().unwrap();
    let report = VerifyReport {
        ok: false,
        root: dir.path().display().to_string(),
        failed: vec!["fail".to_owned()],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        sensors: vec![SensorResult {
            fix: None,
            name: "fail".to_owned(),
            ok: false,
            exit_code: Some(1),
            duration_ms: 1,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: "boom".to_owned(),
        }],
        signal_set: None,
        selection: None,
    };

    record_verify(
        dir.path(),
        &report,
        &[],
        &BeatScope::Global,
        &crate::config::rust_default(),
        None,
        &std::collections::BTreeMap::new(),
        None,
    )
    .await
    .unwrap();

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let beats = do_harness_db::list_beats(&conn, None).await.unwrap();
    assert_eq!(beats.len(), 1);
    assert_eq!(beats[0].beat_type, BeatType::Sensor);
    assert_eq!(beats[0].status, BeatStatus::Failed);
    assert_eq!(beats[0].sensor_exit_code, Some(1));
    let sig = do_harness_db::get_error_signature(&conn, "sensor:fail", "global")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sig.attempt_count, 1);
    assert_eq!(sig.message.as_deref(), Some("boom"));
}

#[tokio::test(flavor = "current_thread")]
async fn record_verify_skips_signatures_when_all_pass() {
    let dir = tempfile::tempdir().unwrap();
    let report = VerifyReport {
        ok: true,
        root: dir.path().display().to_string(),
        failed: vec![],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        sensors: vec![SensorResult {
            fix: None,
            name: "fmt".to_owned(),
            ok: true,
            exit_code: Some(0),
            duration_ms: 1,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: String::new(),
        }],
        signal_set: None,
        selection: None,
    };

    record_verify(
        dir.path(),
        &report,
        &[],
        &BeatScope::Global,
        &crate::config::rust_default(),
        None,
        &std::collections::BTreeMap::new(),
        None,
    )
    .await
    .unwrap();

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let beats = do_harness_db::list_beats(&conn, None).await.unwrap();
    assert_eq!(beats.len(), 1);
    assert_eq!(beats[0].status, BeatStatus::Ok);
    assert!(
        do_harness_db::get_error_signature(&conn, "sensor:fmt", "global")
            .await
            .unwrap()
            .is_none()
    );
}

/// A blocked sensor is skipped entirely: no beat, no signature bump.
#[tokio::test(flavor = "current_thread")]
async fn record_verify_skips_blocked_sensor_signature() {
    let dir = tempfile::tempdir().unwrap();
    let report = VerifyReport {
        ok: false,
        root: dir.path().display().to_string(),
        failed: vec!["halted".to_owned()],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        sensors: vec![SensorResult {
            fix: None,
            name: "halted".to_owned(),
            ok: false,
            exit_code: None,
            duration_ms: 0,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: "halted: ...".to_owned(),
        }],
        signal_set: None,
        selection: None,
    };

    record_verify(
        dir.path(),
        &report,
        &["halted".to_owned()],
        &BeatScope::Global,
        &crate::config::rust_default(),
        None,
        &std::collections::BTreeMap::new(),
        None,
    )
    .await
    .unwrap();

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let beats = do_harness_db::list_beats(&conn, None).await.unwrap();
    assert_eq!(beats.len(), 0);
    assert!(
        do_harness_db::get_error_signature(&conn, "sensor:halted", "global")
            .await
            .unwrap()
            .is_none()
    );
}

/// `struck_sensors` halts names at the strike threshold and ignores the rest.
#[tokio::test(flavor = "current_thread")]
async fn struck_sensors_halts_only_struck_out_names() {
    let dir = tempfile::tempdir().unwrap();
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    for _ in 0..FAIL_FAST_STRIKES {
        do_harness_db::bump_error_signature(&conn, "sensor:struck", "global", Some("boom"))
            .await
            .unwrap();
    }
    for _ in 0..FAIL_FAST_STRIKES - 1 {
        do_harness_db::bump_error_signature(&conn, "sensor:close", "global", Some("boom"))
            .await
            .unwrap();
    }

    let names = vec!["struck".to_owned(), "close".to_owned(), "fresh".to_owned()];
    let blocked = struck_sensors(dir.path(), &names, "global").await.unwrap();
    assert_eq!(blocked, vec!["struck".to_owned()]);
    assert_eq!(
        struck_sensors(dir.path(), &[], "global")
            .await
            .unwrap()
            .len(),
        0
    );
}

/// A passing sensor resets its strike counter so fail-fast recovers.
mod truncation;

#[tokio::test(flavor = "current_thread")]
async fn record_verify_resets_strikes_on_pass() {
    let dir = tempfile::tempdir().unwrap();
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    for _ in 0..FAIL_FAST_STRIKES {
        do_harness_db::bump_error_signature(&conn, "sensor:fmt", "global", Some("boom"))
            .await
            .unwrap();
    }
    drop(conn);

    let report = VerifyReport {
        ok: true,
        root: dir.path().display().to_string(),
        failed: vec![],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        sensors: vec![SensorResult {
            fix: None,
            name: "fmt".to_owned(),
            ok: true,
            exit_code: Some(0),
            duration_ms: 1,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: String::new(),
        }],
        signal_set: None,
        selection: None,
    };
    record_verify(
        dir.path(),
        &report,
        &[],
        &BeatScope::Global,
        &crate::config::rust_default(),
        None,
        &std::collections::BTreeMap::new(),
        None,
    )
    .await
    .unwrap();

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    assert!(
        do_harness_db::get_error_signature(&conn, "sensor:fmt", "global")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        struck_sensors(dir.path(), &["fmt".to_owned()], "global")
            .await
            .unwrap()
            .len(),
        0
    );
}

/// Beats and signatures are scoped to the active task when one is set.
#[tokio::test(flavor = "current_thread")]
async fn record_verify_scopes_to_task() {
    let dir = tempfile::tempdir().unwrap();
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let (task_id, _) = do_harness_db::insert_task_with_event(
        &conn,
        &do_harness_db::NewTask {
            title: "slice",
            method: Some("vertical-event-slice"),
            subtask_index: 0,
            precondition: None,
            parent_id: None,
        },
    )
    .await
    .unwrap();
    drop(conn);

    let report = VerifyReport {
        ok: false,
        root: dir.path().display().to_string(),
        failed: vec!["check".to_owned()],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        sensors: vec![SensorResult {
            fix: None,
            name: "check".to_owned(),
            ok: false,
            exit_code: Some(1),
            duration_ms: 1,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: "E0308".to_owned(),
        }],
        signal_set: None,
        selection: None,
    };
    record_verify(
        dir.path(),
        &report,
        &[],
        &BeatScope::Task(task_id),
        &crate::config::rust_default(),
        None,
        &std::collections::BTreeMap::new(),
        None,
    )
    .await
    .unwrap();

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    assert_eq!(
        do_harness_db::list_beats(&conn, Some(task_id))
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        do_harness_db::get_error_signature(&conn, "sensor:check", "global")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        do_harness_db::get_error_signature(&conn, "sensor:check", &format!("task:{task_id}"))
            .await
            .unwrap()
            .unwrap()
            .attempt_count,
        1
    );
}

#[tokio::test(flavor = "current_thread")]
async fn record_verify_scopes_to_branch() {
    let dir = tempfile::tempdir().unwrap();
    let report = VerifyReport {
        ok: true,
        root: dir.path().display().to_string(),
        failed: Vec::new(),
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        sensors: vec![SensorResult {
            fix: None,
            name: "fmt".to_owned(),
            ok: true,
            exit_code: Some(0),
            duration_ms: 1,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: String::new(),
        }],
        signal_set: None,
        selection: None,
    };

    let scope = BeatScope::Branch("feat/feature-a".to_string());
    record_verify(
        dir.path(),
        &report,
        &[],
        &scope,
        &crate::config::rust_default(),
        None,
        &std::collections::BTreeMap::new(),
        None,
    )
    .await
    .unwrap();

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let beats = do_harness_db::list_beats(&conn, None).await.unwrap();
    assert_eq!(beats.len(), 1);
    assert_eq!(
        beats[0].scope,
        BeatScope::Branch("feat/feature-a".to_owned())
    );
    assert_eq!(beats[0].task_id, None);

    let scoped = do_harness_db::list_beats_by_scope(&conn, "branch:feat/feature-a")
        .await
        .unwrap();
    assert_eq!(scoped.len(), 1);
}

#[test]
fn beat_scope_resolution_precedence() {
    let dir = tempfile::tempdir().unwrap();

    // Explicit global flag wins:
    assert_eq!(
        resolve_scope(dir.path(), Some("42"), true),
        BeatScope::Global
    );
    assert_eq!(resolve_scope(dir.path(), None, true), BeatScope::Global);

    // Explicit task ID:
    assert_eq!(
        resolve_scope(dir.path(), Some("42"), false),
        BeatScope::Task(42)
    );

    // Explicit task = "global":
    assert_eq!(
        resolve_scope(dir.path(), Some("global"), false),
        BeatScope::Global
    );

    // Outside git repo with no task/global defaults to Global:
    assert_eq!(resolve_scope(dir.path(), None, false), BeatScope::Global);
}
