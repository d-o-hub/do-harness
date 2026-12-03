#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use super::apply;
use crate::config::RepairSpec;
use crate::job::receipt::{JobReceipt, JobState, RECEIPT_SCHEMA_VERSION, VerificationRecord};

const TIMEOUT: Duration = Duration::from_secs(20);
const FAILING_EXIT: &str = "exit 3";

fn receipt() -> JobReceipt {
    JobReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        job_id: "repair-test".to_owned(),
        spec_digest: "digest".to_owned(),
        task: "repair".to_owned(),
        revision: "HEAD".to_owned(),
        resolved_revision: "resolved".to_owned(),
        signal_set: "verification".to_owned(),
        isolation: "test-harness".to_owned(),
        executor: "sh".to_owned(),
        accounting: "unavailable".to_owned(),
        attempts_limit: 1,
        attempts_used: 1,
        started_at: 0,
        deadline_at: 10,
        state: JobState::Running,
        blocked: None,
        attempts: Vec::new(),
        applied_repairs: Vec::new(),
        workspace: "workspace".to_owned(),
        workspace_removed: false,
    }
}

fn verification() -> VerificationRecord {
    VerificationRecord {
        state: "red".to_owned(),
        reason: "failed".to_owned(),
        failed: vec!["fmt".to_owned()],
        unrunnable: Vec::new(),
    }
}

fn shell_repair(script: &str) -> RepairSpec {
    RepairSpec {
        sensor: "fmt".to_owned(),
        argv: vec!["sh".to_owned(), "-c".to_owned(), script.to_owned()],
    }
}

#[cfg(unix)]
#[test]
fn failing_repair_is_reported_failed_not_applied() {
    let root = tempfile::tempdir().unwrap();
    let mut receipt = receipt();
    let report = apply(
        &[shell_repair(FAILING_EXIT)],
        Some(&verification()),
        &mut receipt,
        root.path(),
        root.path(),
        TIMEOUT,
    )
    .unwrap();

    assert_eq!(report.applied, Vec::<String>::new());
    assert_eq!(report.failed.len(), 1);
    assert!(report.failed[0].contains("exited with code 3"));
}

#[cfg(unix)]
#[test]
fn successful_repair_is_reported_applied() {
    let root = tempfile::tempdir().unwrap();
    let mut receipt = receipt();
    let report = apply(
        &[shell_repair("exit 0")],
        Some(&verification()),
        &mut receipt,
        root.path(),
        root.path(),
        TIMEOUT,
    )
    .unwrap();

    assert_eq!(report.applied.len(), 1);
    assert_eq!(report.failed, Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn repair_is_not_run_when_the_receipt_cannot_be_saved() {
    let root = tempfile::tempdir().unwrap();
    // A file where the jobs directory must go makes every save fail.
    std::fs::write(root.path().join(".do-harness"), "blocker").unwrap();
    let marker = root.path().join("ran");
    let script = format!("touch {}", marker.display());
    let mut receipt = receipt();

    let result = apply(
        &[shell_repair(&script)],
        Some(&verification()),
        &mut receipt,
        root.path(),
        root.path(),
        TIMEOUT,
    );

    assert!(result.is_err());
    assert!(!marker.exists());
    assert_eq!(receipt.applied_repairs, Vec::<String>::new());
}
