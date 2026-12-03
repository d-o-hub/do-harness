//! Shared invocation of the `GitHub` CLI (`gh`).
//!
//! Four modules read `GitHub` metadata (`pr`, `dora`, `ci_explain`, and the
//! PR-loop measures). They differed only in the command they run, so the
//! process plumbing — working directory, spawn context, non-zero-exit error,
//! bounded wall clock, and JSON decoding — lives here once.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::shell;

/// Wall-clock budget for one `gh` invocation.
pub const GH_TIMEOUT: Duration = Duration::from_secs(120);
/// Poll interval while waiting for `gh`.
const GH_POLL: Duration = Duration::from_millis(20);

/// Builds a `gh` command rooted at `root`; `gh` never prompts.
#[must_use]
pub fn command(root: &Path) -> Command {
    let mut command = Command::new("gh");
    command.current_dir(root).env("GH_PROMPT_DISABLED", "1");
    command
}

/// Reads a child pipe to EOF on its own thread.
///
/// The reader must not block the wait loop: a child that fills a pipe would
/// otherwise never exit, and the timeout would fire on a healthy process.
fn read_pipe(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buffer);
        }
        buffer
    })
}

/// Waits for `child`, killing its process tree once `timeout` elapses.
fn wait_bounded(child: &mut Child, timeout: Duration, what: &str) -> Result<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if Instant::now() >= deadline => {
                shell::kill_tree(child);
                bail!("gh {what} timed out after {}s", timeout.as_secs());
            }
            Ok(None) => std::thread::sleep(GH_POLL),
            Err(error) => bail!("wait for gh {what} failed: {error}"),
        }
    }
}

/// Runs `command` in a private process group with a bounded wall clock,
/// optionally feeding `body` on stdin.
///
/// A hung child must not hang the CLI, so it and its descendants are killed
/// when `timeout` expires.
///
/// # Errors
///
/// Returns an error when the child cannot be spawned, stdin cannot be
/// written, or the budget expires.
pub fn run_bounded(
    mut command: Command,
    body: Option<&str>,
    timeout: Duration,
    what: &str,
) -> Result<Output> {
    shell::configure_process_group(&mut command);
    command
        .stdin(if body.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .with_context(|| format!("failed to run gh {what} (is the GitHub CLI installed?)"))?;
    // Drain the output pipes before writing the body: a child that fills a pipe
    // while we are still writing stdin would deadlock both sides.
    let stdout = read_pipe(child.stdout.take());
    let stderr = read_pipe(child.stderr.take());
    if let Some(body) = body {
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(error) = stdin.write_all(body.as_bytes()) {
                shell::kill_tree(&mut child);
                return Err(error).with_context(|| format!("write gh {what} stdin"));
            }
        }
    }
    let status = wait_bounded(&mut child, timeout, what)?;
    Ok(Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// Runs a `gh` command under [`GH_TIMEOUT`].
///
/// # Errors
///
/// See [`run_bounded`].
pub fn run(command: Command, body: Option<&str>, what: &str) -> Result<Output> {
    run_bounded(command, body, GH_TIMEOUT, what)
}

/// Runs `gh` with `args`, returning its captured output.
///
/// `what` names the operation in both failure messages, so a missing or
/// unauthenticated CLI stays actionable.
///
/// # Errors
///
/// Returns an error when `gh` cannot be spawned, times out, or exits non-zero.
pub fn output(root: &Path, args: &[&str], what: &str) -> Result<Output> {
    let mut gh = command(root);
    gh.args(args);
    let output = run(gh, None, what)?;
    if !output.status.success() {
        bail!(
            "gh {what} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output)
}

/// Runs `gh` with `args` and parses stdout as a single JSON document.
///
/// # Errors
///
/// Returns an error when `gh` fails or the payload does not match `T`.
pub fn json<T: serde::de::DeserializeOwned>(root: &Path, args: &[&str], what: &str) -> Result<T> {
    let output = output(root, args, what)?;
    serde_json::from_slice(&output.stdout).with_context(|| format!("unexpected gh {what} JSON"))
}

/// Runs `gh` with `args`, returning the captured output and its stderr even
/// when the command exits non-zero.
///
/// The caller inspects [`Output::status`] and the stderr text to distinguish
/// HTTP failures (e.g. `403`/`422`) from other errors, so per-command retry
/// policy stays with the command rather than the transport.
///
/// # Errors
///
/// Returns an error when `gh` cannot be spawned or times out.
pub fn try_output(root: &Path, args: &[&str], what: &str) -> Result<(Output, String)> {
    let mut gh = command(root);
    gh.args(args);
    let output = run(gh, None, what)?;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    Ok((output, stderr))
}

#[cfg(test)]
#[path = "gh_tests.rs"]
mod tests;
