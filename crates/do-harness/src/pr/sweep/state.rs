//! Versioned audit and resume state for the PR sweep.
//!
//! The state file lives under the resolved git metadata directory via
//! `git rev-parse --git-path pr-triage/sweep-state-v1.json` — never a hard
//! `.git` path, because worktrees and unusual gitdirs resolve differently.
//!
//! Receipts are never cached approvals: every re-entry reloads comments,
//! checks, and policy from scratch. The state only records what *happened*
//! so an interrupted run can reconcile an uncertain prior mutation before it
//! is repeated (for example an update-branch request that may or may not have
//! landed).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::pr::gh;
use crate::util::write_atomic;

/// Relative state path inside the git metadata directory.
pub const STATE_GIT_PATH: &str = "pr-triage/sweep-state-v1.json";

/// Schema version of the sweep state file.
pub const STATE_SCHEMA_VERSION: u32 = 1;

/// Per-PR audit record.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrAudit {
    /// Terminal outcome code when this PR completed a run.
    pub outcome: Option<String>,
    /// Head SHA observed when the audit was written.
    pub head_sha: Option<String>,
    /// Base SHA observed when the audit was written.
    pub base_sha: Option<String>,
    /// Merge commit SHA after a direct merge.
    pub merge_sha: Option<String>,
    /// Post-merge main verification: `pass`, `regression`, or `unknown`.
    pub post_merge: Option<String>,
    /// Whether an armed auto-merge request was disarmed in a prior run.
    pub disarmed_auto_merge: bool,
    /// Whether a branch update was requested in a prior run.
    pub update_requested: bool,
    /// Head SHA pinned when the last update was requested.
    pub update_expected_head: Option<String>,
    /// Whether the documented dependency-bot rebase command was posted at least
    /// once for this PR (#518).
    ///
    /// Kept separately from the head it was posted at so the report can say the
    /// fallback was used, while `rebase_comment_head` keeps "once per head".
    #[serde(default)]
    pub rebase_comment_posted: bool,
    /// The head SHA the rebase comment was last posted at.
    ///
    /// A repeat request for the same head cannot help — the bot either already
    /// rebased (the head would have moved) or will not — so this is the guard
    /// that makes the comment at most one per head rather than one per run.
    #[serde(default)]
    pub rebase_comment_head: Option<String>,
}

/// Mode record for one sweep run.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeRecord {
    /// Read-only inventory and report.
    pub dry_run: bool,
    /// Authorize owned/bot branch updates and auto-merge disarm.
    pub execute: bool,
    /// Also authorize eligible merges and closures.
    pub merge: bool,
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| i64::try_from(duration.as_secs()).unwrap_or(0))
}

/// The persisted sweep state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SweepStateV1 {
    /// Schema version.
    pub schema_version: u32,
    /// Mode of the run that wrote this state.
    pub mode: ModeRecord,
    /// UTC epoch seconds when the run started.
    pub created_at_unix: i64,
    /// Per-PR audit records.
    pub prs: BTreeMap<u64, PrAudit>,
}

impl SweepStateV1 {
    /// A fresh state for `mode`.
    #[must_use]
    pub fn fresh(mode: ModeRecord) -> Self {
        Self {
            schema_version: STATE_SCHEMA_VERSION,
            mode,
            created_at_unix: now_unix(),
            prs: BTreeMap::new(),
        }
    }

    /// Loads the state file, starting fresh only when it is absent.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read or is malformed, so a
    /// corrupt audit record is never silently discarded and overwritten.
    pub fn load(path: &Path) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::fresh(ModeRecord {
                    dry_run: true,
                    execute: false,
                    merge: false,
                }));
            }
            Err(error) => {
                return Err(error).with_context(|| format!("read {}", path.display()));
            }
        };
        serde_json::from_str(&text).with_context(|| {
            format!(
                "malformed sweep state at {}; fix or remove it to start fresh",
                path.display()
            )
        })
    }

    /// Persists the state atomically (parent directories are created).
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be written.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)?;
        write_atomic(path, text.as_bytes())
    }

    /// Reconciles an uncertain prior branch-update request.
    ///
    /// If the recorded expected head is still the current head *and* the PR
    /// is still behind, the prior update never landed, so the request can be
    /// repeated. If the head moved, the update (or author work) landed and the
    /// next run revalidates from scratch; either way the flag is cleared so a
    /// repeat never assumes stale history.
    pub fn reconcile(&mut self, root: &Path, open_numbers: &[u64]) {
        for number in open_numbers {
            let Some(audit) = self.prs.get_mut(number) else {
                continue;
            };
            if !audit.update_requested {
                continue;
            }
            if gh::readiness_view(root, *number).is_err() {
                // Keep the uncertain flag until the state can be observed.
                continue;
            }
            // Whether the prior request landed or not, the next run re-reads
            // the head and revalidates from scratch; never assume stale
            // history.
            audit.update_requested = false;
            audit.update_expected_head = None;
        }
    }
}

/// Resolves the state file path under the git metadata directory.
///
/// Falls back to `<root>/.git/pr-triage/…` when the repo is not a git
/// worktree (or git is unavailable); the sweep itself still requires gh.
#[must_use]
pub fn state_path(root: &Path) -> PathBuf {
    let output = crate::changes::git_command(root)
        .args(["rev-parse", "--git-path", STATE_GIT_PATH])
        .output();
    if let Ok(output) = output {
        if output.status.success() {
            let raw = String::from_utf8_lossy(&output.stdout);
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                let path = PathBuf::from(trimmed);
                if path.is_absolute() {
                    return path;
                }
                return root.join(path);
            }
        }
    }
    root.join(".git").join(STATE_GIT_PATH)
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
