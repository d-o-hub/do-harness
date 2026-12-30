//! Shared invocation of the `GitHub` CLI (`gh`).
//!
//! Four modules read `GitHub` metadata (`pr`, `dora`, `ci_explain`, and the
//! PR-loop measures). They differed only in the command they run, so the
//! process plumbing — working directory, spawn context, non-zero-exit error,
//! bounded wall clock, and JSON decoding — lives here once.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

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

fn read_all(mut pipe: impl Read) -> io::Result<Vec<u8>> {
    let mut buffer = Vec::new();
    pipe.read_to_end(&mut buffer)?;
    Ok(buffer)
}

/// Reads a child pipe to EOF on its own thread.
///
/// The reader must not block the wait loop: a child that fills a pipe would
/// otherwise never exit, and the timeout would fire on a healthy process.
fn read_pipe(pipe: impl Read + Send + 'static) -> JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || read_all(pipe))
}

fn write_pipe(mut pipe: impl Write + Send + 'static, body: String) -> JoinHandle<io::Result<()>> {
    thread::spawn(move || pipe.write_all(body.as_bytes()))
}

fn join_finished<T>(
    worker: &mut Option<JoinHandle<T>>,
    what: &str,
    operation: &str,
) -> Result<Option<T>> {
    if !worker.as_ref().is_some_and(JoinHandle::is_finished) {
        return Ok(None);
    }
    let Some(worker) = worker.take() else {
        return Ok(None);
    };
    worker
        .join()
        .map(Some)
        .map_err(|_| anyhow!("gh {what} {operation} worker panicked"))
}

fn join_remaining<T>(worker: Option<JoinHandle<T>>, what: &str, operation: &str) -> Result<()> {
    if let Some(worker) = worker {
        worker
            .join()
            .map_err(|_| anyhow!("gh {what} {operation} worker panicked"))?;
    }
    Ok(())
}

fn take_io_error<T>(result: &mut Option<io::Result<T>>) -> Option<io::Error> {
    if !result.as_ref().is_some_and(std::result::Result::is_err) {
        return None;
    }
    match result.take() {
        Some(Err(error)) => Some(error),
        _ => None,
    }
}

struct Workers {
    stdin: Option<JoinHandle<io::Result<()>>>,
    stdout: Option<JoinHandle<io::Result<Vec<u8>>>>,
    stderr: Option<JoinHandle<io::Result<Vec<u8>>>>,
}

struct Results {
    status: Option<ExitStatus>,
    stdin: Option<io::Result<()>>,
    stdout: Option<io::Result<Vec<u8>>>,
    stderr: Option<io::Result<Vec<u8>>>,
}

impl Workers {
    fn spawn(child: &mut Child, body: Option<&str>) -> (Self, Results) {
        let (stdin, stdin_result) = match (body, child.stdin.take()) {
            (Some(body), Some(stdin)) => (Some(write_pipe(stdin, body.to_owned())), None),
            (Some(_), None) => (
                None,
                Some(Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "child stdin pipe unavailable",
                ))),
            ),
            (None, _) => (None, Some(Ok(()))),
        };
        let (stdout, stdout_result) = match child.stdout.take() {
            Some(pipe) => (Some(read_pipe(pipe)), None),
            None => (
                None,
                Some(Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "child stdout pipe unavailable",
                ))),
            ),
        };
        let (stderr, stderr_result) = match child.stderr.take() {
            Some(pipe) => (Some(read_pipe(pipe)), None),
            None => (
                None,
                Some(Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "child stderr pipe unavailable",
                ))),
            ),
        };
        (
            Self {
                stdin,
                stdout,
                stderr,
            },
            Results {
                status: None,
                stdin: stdin_result,
                stdout: stdout_result,
                stderr: stderr_result,
            },
        )
    }

    fn join(self, what: &str) -> Result<()> {
        let stdin = join_remaining(self.stdin, what, "stdin");
        let stdout = join_remaining(self.stdout, what, "stdout");
        let stderr = join_remaining(self.stderr, what, "stderr");
        stdin.and(stdout).and(stderr)
    }
}

impl Results {
    fn poll(&mut self, workers: &mut Workers, child: &mut Child, what: &str) -> Result<()> {
        if self.stdin.is_none() {
            if let Some(result) = join_finished(&mut workers.stdin, what, "stdin")? {
                self.stdin = Some(result);
            }
        }
        if self.stdout.is_none() {
            if let Some(result) = join_finished(&mut workers.stdout, what, "stdout")? {
                self.stdout = Some(result);
            }
        }
        if self.stderr.is_none() {
            if let Some(result) = join_finished(&mut workers.stderr, what, "stderr")? {
                self.stderr = Some(result);
            }
        }
        if self.status.is_none() {
            match child.try_wait() {
                Ok(found) => self.status = found,
                Err(error) => bail!("wait for gh {what} failed: {error}"),
            }
        }
        Ok(())
    }

    fn take_failure(&mut self, what: &str) -> Option<anyhow::Error> {
        if let Some(error) = take_io_error(&mut self.stdin) {
            return Some(anyhow::Error::new(error).context(format!("write gh {what} stdin")));
        }
        if let Some(error) = take_io_error(&mut self.stdout) {
            return Some(anyhow::Error::new(error).context(format!("read gh {what} stdout")));
        }
        if let Some(error) = take_io_error(&mut self.stderr) {
            return Some(anyhow::Error::new(error).context(format!("read gh {what} stderr")));
        }
        None
    }

    fn is_complete(&self) -> bool {
        self.status.is_some()
            && self.stdin.as_ref().is_some_and(std::result::Result::is_ok)
            && self.stdout.as_ref().is_some_and(std::result::Result::is_ok)
            && self.stderr.as_ref().is_some_and(std::result::Result::is_ok)
    }

    fn finish(self, failure: Option<anyhow::Error>, what: &str) -> Result<Output> {
        if let Some(error) = failure {
            return Err(error);
        }
        match (self.status, self.stdin, self.stdout, self.stderr) {
            (Some(status), Some(Ok(())), Some(Ok(stdout)), Some(Ok(stderr))) => Ok(Output {
                status,
                stdout,
                stderr,
            }),
            _ => bail!("gh {what} ended without complete process results"),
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
/// Returns an error when the child cannot be spawned, its I/O fails, or the
/// budget expires.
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
    let deadline = Instant::now() + timeout;
    let mut child = command
        .spawn()
        .with_context(|| format!("failed to run gh {what} (is the GitHub CLI installed?)"))?;
    let (mut workers, mut results) = Workers::spawn(&mut child, body);
    let mut failure = None;
    loop {
        if failure.is_none() {
            failure = results.poll(&mut workers, &mut child, what).err();
        }
        if failure.is_none() {
            failure = results.take_failure(what);
        }
        if failure.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            failure = Some(anyhow!("gh {what} timed out after {}s", timeout.as_secs()));
            break;
        }
        if results.is_complete() {
            break;
        }
        thread::sleep(GH_POLL.min(deadline.saturating_duration_since(Instant::now())));
    }
    let leader_exited = results.status.is_some();
    let result = results.finish(failure, what);
    if result.is_err() {
        if leader_exited {
            shell::kill_tree_after_exit(&mut child);
        } else {
            shell::kill_tree(&mut child);
        }
    }
    let workers_result = workers.join(what);
    match result {
        Ok(output) => {
            workers_result?;
            Ok(output)
        }
        Err(error) => Err(error),
    }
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
