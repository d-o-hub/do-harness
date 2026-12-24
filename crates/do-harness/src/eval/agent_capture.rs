//! Process capture for an agent trial: pipes, timeout, and cleanup.
//!
//! Kept beside the runner it serves so the runner itself stays a readable
//! sequence of decisions, and so the classification of a failed capture
//! (`timeout`, unusable evidence, interrupted exit) lives in one place.

use std::io::{Read, Write};
use std::process::ExitStatus;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{self, Receiver},
};
use std::thread;
use std::time::{Duration, Instant};

use crate::eval_walk::ExecStatus;

use super::agent::AgentSpec;

/// Poll interval for agent exit and timeout checks.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const AGENT_OUTPUT_LIMIT_BYTES: usize = crate::config::DEFAULT_OUTPUT_BYTES;
const AGENT_CAPTURE_CHUNK_BYTES: usize = 8192;

#[derive(Default)]
struct AgentPipeOutput {
    bytes: Vec<u8>,
    pub(super) read_error: bool,
}

fn append_bounded(output: &mut Vec<u8>, bytes: &[u8], limit: usize) {
    let remaining = limit.saturating_sub(output.len());
    output.extend_from_slice(&bytes[..bytes.len().min(remaining)]);
}

fn pump_agent_pipe(
    mut pipe: impl Read + Send + 'static,
    redactor: crate::redaction::Redactor,
    total: Arc<AtomicU64>,
    oversized: Arc<AtomicBool>,
) -> Receiver<AgentPipeOutput> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut stream = redactor.stream();
        let mut output = Vec::new();
        let mut chunk = [0; AGENT_CAPTURE_CHUNK_BYTES];
        let mut read_error = false;
        let limit = AGENT_OUTPUT_LIMIT_BYTES;
        let limit_u64 = u64::try_from(limit).unwrap_or(u64::MAX);
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => {
                    let count_u64 = u64::try_from(count).unwrap_or(u64::MAX);
                    let observed = total
                        .fetch_add(count_u64, Ordering::SeqCst)
                        .saturating_add(count_u64);
                    if observed > limit_u64 {
                        oversized.store(true, Ordering::SeqCst);
                    }
                    append_bounded(&mut output, &stream.feed(&chunk[..count], false), limit);
                }
                Err(_) => {
                    read_error = true;
                    break;
                }
            }
        }
        append_bounded(&mut output, &stream.feed(&[], true), limit);
        let _ = sender.send(AgentPipeOutput {
            bytes: output,
            read_error,
        });
    });
    receiver
}

struct AgentPipes {
    stdout: Option<Receiver<AgentPipeOutput>>,
    stderr: Option<Receiver<AgentPipeOutput>>,
    total: Arc<AtomicU64>,
    oversized: Arc<AtomicBool>,
}

pub(super) struct CapturedAgentProcess {
    pub(super) status: Option<ExitStatus>,

    pub(super) stdout: Vec<u8>,

    pub(super) stderr: Vec<u8>,

    pub(super) read_error: bool,

    pub(super) failure: Option<String>,

    pub(super) cleanup_unverified: bool,
}

/// Typed status for a captured failure, classified at the point of capture.
///
/// The mapping is structural rather than textual where the runner knows the
/// cause; `Interrupted` is the fallback because a failure the runner can no
/// longer attribute is not evidence that a check ran and failed.
pub(super) fn status_of_failure(detail: &str) -> ExecStatus {
    if detail.starts_with("agent timed out after") {
        ExecStatus::Timeout
    } else if detail.starts_with("agent output limit exceeded") {
        ExecStatus::InvalidEvidence
    } else if detail.starts_with("agent cleanup unverified") {
        ExecStatus::Interrupted
    } else if detail.starts_with("could not capture agent stdout")
        || detail.starts_with("could not wait for agent")
    {
        ExecStatus::InvalidEvidence
    } else {
        ExecStatus::Interrupted
    }
}

pub(super) fn capture_agent(
    mut child: std::process::Child,
    spec: &AgentSpec,
    prompt: &str,
    redactor: crate::redaction::Redactor,
) -> CapturedAgentProcess {
    if let Some(mut stdin) = child.stdin.take() {
        let prompt = prompt.to_owned();
        thread::spawn(move || {
            let _ = stdin.write_all(prompt.as_bytes());
        });
    }
    let total = Arc::new(AtomicU64::new(0));
    let oversized = Arc::new(AtomicBool::new(false));
    let stdout = child.stdout.take().map(|pipe| {
        pump_agent_pipe(
            pipe,
            redactor.clone(),
            Arc::clone(&total),
            Arc::clone(&oversized),
        )
    });
    let stderr = child
        .stderr
        .take()
        .map(|pipe| pump_agent_pipe(pipe, redactor, Arc::clone(&total), Arc::clone(&oversized)));
    wait_for_agent(
        child,
        spec,
        AgentPipes {
            stdout,
            stderr,
            total,
            oversized,
        },
    )
}

fn receive_agent_pipe(
    receiver: Option<&Receiver<AgentPipeOutput>>,
    output: &mut Option<AgentPipeOutput>,
) {
    if output.is_none() {
        *output = receiver.and_then(|receiver| receiver.try_recv().ok());
    }
}

fn wait_for_agent(
    mut child: std::process::Child,
    spec: &AgentSpec,
    pipes: AgentPipes,
) -> CapturedAgentProcess {
    let AgentPipes {
        stdout,
        stderr,
        total,
        oversized,
    } = pipes;
    let mut stdout_output = stdout.is_none().then(AgentPipeOutput::default);
    let mut stderr_output = stderr.is_none().then(AgentPipeOutput::default);
    let mut failure = (stdout.is_none() || stderr.is_none())
        .then(|| "could not capture agent stdout and stderr".to_owned());
    let started = Instant::now();
    let mut status: Option<ExitStatus> = None;
    let mut cleanup_started = None;
    let mut cleanup_unverified = false;
    loop {
        receive_agent_pipe(stdout.as_ref(), &mut stdout_output);
        receive_agent_pipe(stderr.as_ref(), &mut stderr_output);
        if status.is_none() && cleanup_started.is_none() {
            match child.try_wait() {
                Ok(found) => status = found,
                Err(err) => failure = Some(format!("could not wait for agent: {err}")),
            }
        }
        if failure.is_none() {
            if oversized.load(Ordering::SeqCst) {
                let output_bytes = total.load(Ordering::SeqCst);
                failure = Some(format!(
                    "agent output limit exceeded ({output_bytes} bytes, limit {AGENT_OUTPUT_LIMIT_BYTES})"
                ));
            } else if status.is_none() && started.elapsed() >= spec.timeout {
                failure = Some(format!("agent timed out after {}s", spec.timeout.as_secs()));
            }
        }
        if (status.is_some() || failure.is_some()) && cleanup_started.is_none() {
            crate::shell::kill_tree(&mut child);
            cleanup_started = Some(Instant::now());
        }
        if stdout_output.is_some() && stderr_output.is_some() && cleanup_started.is_some() {
            break;
        }
        if cleanup_started
            .is_some_and(|since: Instant| since.elapsed() >= crate::shell::PROCESS_CLEANUP_BUDGET)
        {
            cleanup_unverified = true;
            break;
        }
        thread::sleep(POLL_INTERVAL);
    }

    let stdout_output = stdout_output.unwrap_or_default();
    let stderr_output = stderr_output.unwrap_or_default();
    CapturedAgentProcess {
        status,
        stdout: stdout_output.bytes,
        stderr: stderr_output.bytes,
        read_error: stdout_output.read_error || stderr_output.read_error,
        failure,
        cleanup_unverified,
    }
}
