//! Agent-run evaluation: real Skill Lift with an external agent in the loop.
//!
//! With `do-harness eval --agent-cmd <command>`, every eval case runs the
//! agent once in its own hermetic sandbox instead of the deterministic
//! walkthrough. The command runs with `cwd` = sandbox root; the case prompt
//! is exported as `DO_HARNESS_PROMPT` and piped on stdin; stdout is saved to
//! `agent_stdout.txt` so fixtures can grade the final answer. The
//! without-skill baseline runs the same agent with the guidance payload
//! stripped, so the delta is real Skill Lift in points.
//!
//! The sandbox is filesystem isolation only (see [`crate::eval_sandbox`]):
//! the agent command runs with the caller's privileges, so only point it at
//! an agent you would run by hand.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{self, Receiver},
};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::eval_sandbox::{InputPolicy, Sandbox};
use crate::eval_walk::{WalkRun, stderr_tail};

use super::grading::{GradeOutcome, SkillEvals, grade_skill, single_case};
use super::trials::{BaselineTrials, TrialCounts};

/// Poll interval for agent exit and timeout checks.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const AGENT_OUTPUT_LIMIT_BYTES: usize = crate::config::DEFAULT_OUTPUT_BYTES;
const AGENT_CAPTURE_CHUNK_BYTES: usize = 8192;

/// External agent invocation settings from `eval --agent-cmd`.
#[derive(Debug, Clone)]
pub(super) struct AgentSpec {
    /// Shell command executed once per eval case.
    pub(super) command: String,
    /// Wall-clock bound; the run is killed when it expires.
    pub(super) timeout: Duration,
    /// Environment variable names the caller explicitly passed with
    /// `--agent-env`; only these survive the per-trial client-state scrub
    /// besides the execution keep-set (#805).
    pub(super) allowed_env: Vec<String>,
    /// External isolation template every launch runs through, already
    /// verified by [`super::agent_isolation::verify`] (#805).
    pub(super) executor: Option<String>,
}

/// One fixture under test, as the agent arm needs it.
///
/// The grader reads `evals` and `skill_dir` from the controller copy, and
/// `inputs` is the declaration resolved once, so every case and both arms get
/// the same workspace shape (#805).
pub(super) struct Fixture<'a> {
    /// Repository root the sandbox mirrors declared inputs from.
    pub(super) real_root: &'a Path,
    /// Controller-owned skill directory the grader reads.
    pub(super) skill_dir: &'a Path,
    /// Skill name, which is also the sandbox's skill directory name.
    pub(super) name: &'a str,
    /// Parsed fixture: prompts, assertions and expected outcomes.
    pub(super) evals: &'a SkillEvals,
    /// Resolved agent-visible inputs.
    pub(super) inputs: &'a InputPolicy,
}

/// Runs every case of `fixture.evals` through the agent, one sandbox per case.
///
/// With `without_guidance`, each sandbox has `SKILL.md` + `references/`
/// stripped before the agent runs: the same task without the skill's
/// guidance, which is the baseline Skill Lift subtracts. The stripped payload
/// is re-checked after every such trial, because an agent that re-creates it
/// (or bootstraps a scaffold containing it) has graded a copy of the guidance;
/// [`BaselineTrials::contaminated_at`] then names the first trial that did, so
/// the caller suppresses the lift instead of averaging a mixed baseline.
///
/// The declared inputs belong to the fixture, so both arms hand the agent the
/// same readable set and the only difference between them stays the guidance
/// payload (#805).
pub(super) async fn check_skill_agent(
    fixture: &Fixture<'_>,
    spec: &AgentSpec,
    without_guidance: bool,
    trials: usize,
) -> Result<BaselineTrials> {
    let Fixture {
        real_root,
        skill_dir,
        name,
        evals,
        inputs,
    } = *fixture;
    let mut total = GradeOutcome::empty();
    let mut contaminated_at: Option<String> = None;
    let num_trials = trials.max(1);
    // One trial is one pass over every case, so a trial only counts as
    // completed once each of its cases ran to a graded outcome.
    let case_count = evals.evals.len();
    let mut per_trial = vec![0usize; num_trials];
    for case in &evals.evals {
        for trial in 1..=num_trials {
            let sandbox = Sandbox::for_skill(real_root, skill_dir, name, inputs)?;
            if without_guidance {
                sandbox.strip_guidance(name)?;
            }
            let root = sandbox.root().to_path_buf();
            let spec = spec.clone();
            let prompt = case.prompt.clone();
            let started = Instant::now();
            let run_root = root.clone();
            let walk = tokio::task::spawn_blocking(move || run_agent(&spec, &prompt, &run_root))
                .await
                .with_context(|| {
                    format!(
                        "agent run task failed for '{name}' case {} trial {trial}",
                        case.id
                    )
                })?;
            let elapsed = started.elapsed().as_secs_f64();

            let case_evals = single_case(evals, case);
            let mut case_outcome = grade_skill(&case_evals, &root, &walk).await?;
            case_outcome.walk_secs = elapsed;
            for c in &mut case_outcome.cases {
                c.trial = Some(trial);
            }
            total.walk_secs += elapsed;
            total.merge_case(case_outcome);
            per_trial[trial - 1] += 1;
            if without_guidance && contaminated_at.is_none() && sandbox.guidance_present(name) {
                contaminated_at = Some(format!("case {} trial {trial}", case.id));
            }
            drop(sandbox);
        }
    }
    let completed = if case_count == 0 {
        0
    } else {
        per_trial.iter().filter(|seen| **seen == case_count).count()
    };
    let counts = TrialCounts {
        requested: num_trials,
        attempted: num_trials,
        completed,
    };
    Ok(BaselineTrials {
        outcome: total,
        counts,
        contaminated_at,
    })
}

/// Runs the agent command once against `root` and returns its outcome.
///
/// The prompt is exported as `DO_HARNESS_PROMPT` and piped on stdin; stdout
/// is always persisted to `<root>/agent_stdout.txt` (even on failure) so a
/// fixture can assert on the final answer and failures stay debuggable.
pub(super) fn run_agent(spec: &AgentSpec, prompt: &str, root: &Path) -> WalkRun {
    run_agent_with_redactor(
        spec,
        prompt,
        root,
        crate::redaction::Redactor::from_environment(&[]),
    )
}

#[derive(Default)]
struct AgentPipeOutput {
    bytes: Vec<u8>,
    read_error: bool,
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

struct CapturedAgentProcess {
    status: Option<ExitStatus>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    read_error: bool,
    failure: Option<String>,
    cleanup_unverified: bool,
}

pub(super) fn run_agent_with_redactor(
    spec: &AgentSpec,
    prompt: &str,
    root: &Path,
    redactor: crate::redaction::Redactor,
) -> WalkRun {
    let bin = match std::env::current_exe() {
        Ok(bin) => bin,
        Err(err) => {
            return WalkRun {
                present: true,
                success: false,
                detail: Some(format!("could not resolve harness binary for agent: {err}")),
            };
        }
    };
    // An isolated run executes through its verified executor; the wrapped
    // command is the only thing that differs from a trusted-local launch.
    let command_text = match &spec.executor {
        Some(template) => match super::agent_isolation::wrap(template, root, &spec.command) {
            Ok(wrapped) => wrapped,
            Err(err) => {
                return WalkRun {
                    present: true,
                    success: false,
                    detail: Some(format!("{err:#}")),
                };
            }
        },
        None => spec.command.clone(),
    };
    let mut command = crate::shell::bash();
    command.arg("-c").arg(&command_text).current_dir(root);
    // Fresh client state per trial: a fresh HOME and temp inside this sandbox,
    // and an environment rebuilt from scratch — only `PATH`, locale, OS
    // infrastructure, and the names the caller explicitly allowed survive
    // (#805). The clear runs first, so the harness contract below is the only
    // `DO_HARNESS_*` the agent ever sees.
    if let Err(err) = super::agent_state::isolate(&mut command, root, &spec.allowed_env) {
        return WalkRun {
            present: true,
            success: false,
            detail: Some(format!("could not isolate agent client state: {err:#}")),
        };
    }
    command
        .env("DO_HARNESS_ROOT", root)
        .env("DO_HARNESS_BIN", &bin)
        .env("DO_HARNESS_PROMPT", prompt)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::shell::configure_process_group(&mut command);
    let child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return WalkRun {
                present: true,
                success: false,
                detail: Some(format!("could not launch agent command: {err}")),
            };
        }
    };

    let captured = capture_agent(child, spec, prompt, redactor);
    let _ = std::fs::write(root.join("agent_stdout.txt"), &captured.stdout);
    let mut failure = captured.failure;
    if captured.cleanup_unverified {
        let cleanup_detail = format!(
            "agent cleanup unverified after {}ms",
            crate::shell::PROCESS_CLEANUP_BUDGET.as_millis()
        );
        failure = Some(match failure {
            Some(primary) => format!("{primary}; {cleanup_detail}"),
            None => cleanup_detail,
        });
    }
    let detail = match failure {
        Some(detail) => Some(detail),
        None if captured.read_error => {
            Some("agent output capture failed while reading a pipe".to_owned())
        }
        None => match captured.status {
            Some(status) if status.success() => None,
            Some(_) => Some(format!(
                "agent command failed: {}",
                stderr_tail(&captured.stderr)
            )),
            None => Some("could not verify agent process exit".to_owned()),
        },
    };
    WalkRun {
        present: true,
        success: detail.is_none(),
        detail,
    }
}

fn capture_agent(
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

#[cfg(test)]
#[path = "agent_run_tests.rs"]
mod tests;
