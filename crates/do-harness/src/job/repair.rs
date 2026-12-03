//! Deterministic mechanical repairs declared by project policy.
//!
//! A repair runs only when its named sensor failed in the same attempt, only
//! inside the job workspace, and at most once per job: its identifier is
//! recorded in the receipt before the command runs, so an interrupted job that
//! resumes never applies a completed side effect twice.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use sha2::Digest;

use crate::config::RepairSpec;
use crate::redaction::Redactor;

use super::executor;
use super::receipt::{JobReceipt, VerificationRecord};

/// What one `apply` pass did.
#[derive(Debug, Default)]
pub(super) struct RepairReport {
    /// Keys of repairs that exited successfully.
    pub applied: Vec<String>,
    /// Repairs that ran without succeeding, each as `key: reason`.
    pub failed: Vec<String>,
}

/// Applies every declared repair whose sensor failed.
///
/// # Errors
///
/// Returns an error, without running that repair, when its key cannot be
/// durably recorded in the receipt first.
pub(super) fn apply(
    repairs: &[RepairSpec],
    verification: Option<&VerificationRecord>,
    receipt: &mut JobReceipt,
    workspace: &Path,
    root: &Path,
    timeout: Duration,
) -> Result<RepairReport> {
    let mut report = RepairReport::default();
    let Some(verification) = verification else {
        return Ok(report);
    };
    let failed: BTreeSet<&str> = verification.failed.iter().map(String::as_str).collect();
    let redactor = Redactor::from_environment(&[]);
    for repair in repairs {
        if !failed.contains(repair.sensor.as_str()) {
            continue;
        }
        let key = key(repair);
        if receipt.applied_repairs.contains(&key) {
            continue;
        }
        // Recorded before it runs: a crash may leave the receipt claiming a
        // repair that did not happen, which is the safe direction for resume.
        receipt.applied_repairs.push(key.clone());
        if let Err(error) = receipt.save(root) {
            receipt.applied_repairs.pop();
            return Err(error.context(format!("repair {key} not run: receipt was not saved")));
        }
        let mut command = crate::shell::command(&repair.argv[0], &repair.argv[1..]);
        command.current_dir(workspace);
        command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        crate::shell::configure_process_group(&mut command);
        let outcome = executor::run_bounded(command, timeout, &redactor);
        match failure_reason(&outcome) {
            None => report.applied.push(key),
            Some(reason) => report.failed.push(format!("{key}: {reason}")),
        }
    }
    Ok(report)
}

/// Why a repair did not succeed; `None` when it exited zero in time.
fn failure_reason(outcome: &executor::BoundedOutput) -> Option<String> {
    if let Some(error) = &outcome.spawn_error {
        return Some(error.clone());
    }
    if outcome.timed_out {
        return Some("timed out".to_owned());
    }
    match outcome.exit_code {
        Some(0) => None,
        Some(code) => Some(format!("exited with code {code}")),
        None => Some("terminated by a signal".to_owned()),
    }
}

/// Stable identifier for one declared repair.
fn key(repair: &RepairSpec) -> String {
    let material = format!("{}\u{0}{}", repair.sensor, repair.argv.join("\u{0}"));
    format!(
        "{}:{}",
        repair.sensor,
        &hex::encode(sha2::Sha256::digest(material.as_bytes()))[..16]
    )
}

// The tests drive repairs through `sh`, which Windows runners lack.
#[cfg(all(test, unix))]
#[path = "repair_tests.rs"]
mod tests;
