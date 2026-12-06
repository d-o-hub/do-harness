//! `do-harness docs sync` — the generated-block drift gate as a native command.
//!
//! Port of `scripts/docs.py sync --check|--write` (#684). That entry point held
//! no checking logic of its own: it launched
//! `cargo test -p do-harness --bin do-harness generated_docs_are_in_sync` and
//! returned the child status, so the gate needed a Python interpreter *and* a
//! test-profile toolchain before it could measure anything. This module calls
//! the renderer and the comparison directly
//! ([`super::sync::check_contract`]) and shares exactly one implementation with
//! the maintenance test, so the sensor and `cargo test` cannot disagree.
//!
//! Exit codes follow the CLI contract: 0 in sync, 1 drift, 2 usage or
//! environment (a `--write` while `CI` is set, or a contract with nothing to
//! compare).

use std::fmt;
use std::path::Path;

use super::contract::CliContract;
use super::sync::{self, Report};
use crate::cli::DocsAction;

/// Refusal message for a `--write` under CI (the retired wrapper's wording,
/// with the command name it now belongs to).
pub const CI_WRITE_REFUSAL: &str = "docs sync: refusing to write generated docs while CI is set; run the check mode in CI and update locally";

/// What the caller asked the gate to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Compare and report (the sensor's mode).
    Check,
    /// Rewrite the fixable blocks in place, then re-verify.
    Write,
}

/// A `docs sync` run that must map to a specific process exit code.
#[derive(Debug)]
pub enum SyncError {
    /// The committed blocks do not match the CLI: exit 1.
    Violation(String),
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(message) | Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for SyncError {}

/// Runs `do-harness docs sync` against this binary's own Clap definitions.
///
/// Prints the verdict or the failure report; the caller classifies the error
/// into an exit code.
///
/// # Errors
///
/// Returns [`SyncError::Violation`] when a block drifted, is missing, or is
/// obsolete, and [`SyncError::Usage`] when the run cannot be measured at all.
pub fn run(root: &Path, action: &DocsAction) -> Result<(), SyncError> {
    let DocsAction::Sync { write, .. } = action else {
        return Err(SyncError::Usage(
            "docs sync: the link gate is `do-harness docs links`".to_owned(),
        ));
    };
    let mode = if *write { Mode::Write } else { Mode::Check };
    match run_contract(root, &super::contract::build(), mode, sync::ci_is_set()) {
        Ok(message) => {
            println!("{message}");
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// Runs the gate against an explicit contract and CI state (fixtures use this).
///
/// # Errors
///
/// As [`run`].
pub fn run_contract(
    root: &Path,
    contract: &CliContract,
    mode: Mode,
    ci_is_set: bool,
) -> Result<String, SyncError> {
    if mode == Mode::Write && ci_is_set {
        return Err(SyncError::Usage(String::from(CI_WRITE_REFUSAL)));
    }
    let report = sync::check_contract(root, contract);
    if mode == Mode::Check {
        return if report.is_clean() {
            Ok(in_sync_message("in sync", &report))
        } else {
            Err(SyncError::Violation(report.message()))
        };
    }
    if report.is_clean() {
        return Ok(in_sync_message("already in sync", &report));
    }
    apply(root, contract, &report)
}

/// Rewrites the fixable blocks, then re-verifies the whole set.
fn apply(root: &Path, contract: &CliContract, report: &Report) -> Result<String, SyncError> {
    let changed = report.apply(root).map_err(SyncError::Violation)?;
    let verification = sync::check_contract(root, contract);
    if !verification.is_clean() {
        return Err(SyncError::Violation(format!(
            "post-write verification failed:\n{}",
            verification.message()
        )));
    }
    if changed.is_empty() {
        return Ok(in_sync_message("already in sync", &verification));
    }
    let mut out = format!("updated {}:", blocks(changed.len()));
    for item in &changed {
        out.push_str("\n  ");
        out.push_str(item);
    }
    out.push('\n');
    out.push_str(&in_sync_message("in sync", &verification));
    Ok(out)
}

/// The pass line, always naming how many blocks the verdict covers so a run
/// that compared nothing cannot read as green.
fn in_sync_message(state: &str, report: &Report) -> String {
    format!(
        "generated documentation is {state}: {} verified",
        blocks(report.checked)
    )
}

/// `1 generated block`, `37 generated blocks`.
fn blocks(count: usize) -> String {
    if count == 1 {
        format!("{count} generated block")
    } else {
        format!("{count} generated blocks")
    }
}
