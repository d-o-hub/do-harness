//! Clean, isolated snapshots of two revisions for `do-harness eval compare`.
//!
//! A comparison must never move or clean the caller's checkout: the reviewer
//! being compared is usually running in the tree under review. Each revision is
//! therefore resolved to a commit and extracted with `git archive` into a
//! temporary directory, which produces a plain file copy with no worktree
//! registration, so concurrent or repeated runs never collide with stale git
//! state and an interrupted run leaves the checkout exactly as it was.

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};
use tempfile::TempDir;

fn usage_error(message: String) -> anyhow::Error {
    anyhow::Error::from(crate::exit::UsageError::msg(message))
}

/// Resolves a git revision to a full commit SHA.
///
/// # Errors
///
/// Returns a usage error when `rev` does not name a commit in `root`, naming
/// the revision the caller asked for rather than the resolved spelling.
pub(super) fn resolve_revision(root: &Path, rev: &str) -> Result<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--verify", &format!("{rev}^{{commit}}")])
        .current_dir(root)
        .output()
        .with_context(|| format!("failed to run git rev-parse for '{rev}'"))?;
    if !output.status.success() {
        return Err(usage_error(format!(
            "cannot resolve revision '{rev}': {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Creates a clean isolated snapshot of `sha` via `git archive`.
///
/// The snapshot is extracted to a temporary directory, so the caller's working
/// tree — including any uncommitted changes — is never touched.
///
/// # Errors
///
/// Returns a usage error when the archive cannot be produced or extracted.
pub(super) fn create_snapshot(root: &Path, sha: &str) -> Result<TempDir> {
    let tmp = tempfile::Builder::new()
        .prefix("do-harness-eval-compare-")
        .tempdir()
        .context("cannot create snapshot directory")?;

    // `git archive <sha> | tar -xf - -C <tmp>` produces a clean copy of the tree.
    let archive = Command::new("git")
        .args(["archive", sha])
        .current_dir(root)
        .output()
        .with_context(|| format!("failed to run git archive for {sha}"))?;
    if !archive.status.success() {
        return Err(usage_error(format!(
            "cannot create snapshot for {sha}: {}",
            String::from_utf8_lossy(&archive.stderr).trim()
        )));
    }
    let mut child = Command::new("tar")
        .args(["-xf", "-", "-C"])
        .arg(tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| "failed to spawn tar for snapshot extraction")?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin
            .write_all(&archive.stdout)
            .with_context(|| "failed to pipe archive to tar")?;
    }
    let output = child
        .wait_with_output()
        .with_context(|| "failed to wait for tar")?;
    if !output.status.success() {
        return Err(usage_error(format!(
            "cannot extract snapshot for {sha}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(tmp)
}
