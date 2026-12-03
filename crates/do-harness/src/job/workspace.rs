//! Disposable job workspaces.
//!
//! # Isolation boundary (be explicit)
//!
//! A git worktree isolates the *checkout*: the executor writes into a
//! throwaway directory created from a pinned commit, never into the caller's
//! working tree. It is **not** a process, network, or filesystem sandbox — the
//! executor still runs with the caller's privileges and syscall access. The
//! spec must therefore name the external mechanism that provides that
//! isolation; this CLI records the declaration and never claims to verify it.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::Result;

use super::executor::{BoundedOutput, run_bounded};
use crate::exit::UsageError;
use crate::redaction::Redactor;
use crate::shell;

/// Wall-clock budget for one `git` invocation.
const GIT_TIMEOUT: Duration = Duration::from_secs(120);

/// Builds `git -C root` so every call shares one working-directory rule.
fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(root);
    command
}

/// Runs `command` under `timeout`, failing on spawn error or timeout.
fn run_git(mut command: Command, timeout: Duration) -> Result<BoundedOutput> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    shell::configure_process_group(&mut command);
    let output = run_bounded(command, timeout, &Redactor::from_environment(&[]));
    if let Some(error) = &output.spawn_error {
        return Err(UsageError::msg(error.clone()).into());
    }
    if output.timed_out {
        return Err(UsageError::msg(format!(
            "git timed out after {}s",
            timeout.as_secs()
        ))
        .into());
    }
    Ok(output)
}

/// Resolves `revision` to the commit the workspace must be created from.
///
/// # Errors
///
/// Returns a usage error when `root` is not a git repository or the revision
/// does not resolve to a commit.
pub fn resolve_revision(root: &Path, revision: &str) -> Result<String> {
    let expression = format!("{revision}^{{commit}}");
    let mut command = git(root);
    command.args(["rev-parse", "--verify", "--quiet", &expression]);
    let output = run_git(command, GIT_TIMEOUT)?;
    if output.exit_code != Some(0) {
        return Err(UsageError::msg(format!(
            "revision '{revision}' does not resolve to a commit in {}",
            root.display()
        ))
        .into());
    }
    let sha = output.stdout.trim().to_owned();
    if sha.is_empty() || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(UsageError::msg(format!(
            "revision '{revision}' resolved to an unexpected object id"
        ))
        .into());
    }
    Ok(sha)
}

/// Creates the disposable worktree at `workspace` from `sha`.
///
/// An existing workspace is reused: that is the interrupted-job case, where
/// resume must not discard work in progress. Any other existing path is
/// refused rather than overwritten.
///
/// # Errors
///
/// Returns a usage error when the worktree cannot be created.
pub fn prepare(root: &Path, workspace: &Path, sha: &str) -> Result<()> {
    if workspace.is_dir() {
        return Ok(());
    }
    if workspace.exists() {
        return Err(UsageError::msg(format!(
            "job workspace {} exists and is not a directory",
            workspace.display()
        ))
        .into());
    }
    if let Some(parent) = workspace.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            anyhow::Error::from(UsageError::msg(format!(
                "failed to create {}: {error}",
                parent.display()
            )))
        })?;
    }
    let mut command = git(root);
    command
        .args(["worktree", "add", "--detach"])
        .arg(workspace)
        .arg(sha);
    let output = run_git(command, GIT_TIMEOUT)?;
    if output.exit_code != Some(0) {
        return Err(UsageError::msg(format!(
            "failed to create job workspace at {}: {}",
            workspace.display(),
            output.stderr.trim()
        ))
        .into());
    }
    Ok(())
}

/// Removes a disposable worktree, returning whether it is gone.
///
/// A failed removal is reported rather than ignored, but never turns a
/// verified outcome into a failure: the receipt records that the workspace
/// still exists for cleanup.
#[must_use]
pub fn remove(root: &Path, workspace: &Path) -> bool {
    if !workspace.exists() {
        return true;
    }
    let mut command = git(root);
    command
        .args(["worktree", "remove", "--force"])
        .arg(workspace);
    match run_git(command, GIT_TIMEOUT) {
        Ok(output) if output.exit_code == Some(0) => {
            if let Err(error) = std::fs::remove_dir_all(workspace) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    eprintln!(
                        "warning: failed to remove job workspace {}: {error}",
                        workspace.display()
                    );
                }
            }
        }
        Ok(output) => eprintln!(
            "warning: git worktree remove failed for {}: {}",
            workspace.display(),
            output.stderr.trim()
        ),
        Err(error) => eprintln!(
            "warning: git worktree remove failed for {}: {error}",
            workspace.display()
        ),
    }
    !workspace.exists()
}

// The timeout tests stall a child with `sleep`, which Windows runners lack.
#[cfg(all(test, unix))]
#[path = "workspace_tests.rs"]
mod tests;
