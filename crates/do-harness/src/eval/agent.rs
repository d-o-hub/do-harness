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

use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::eval_sandbox::{InputPolicy, Sandbox};
use crate::eval_walk::{ExecStatus, WalkRun, stderr_tail};

use super::agent_capture::{capture_agent, status_of_failure};
use super::grading::{GradeOutcome, SkillEvals, grade_skill, single_case};
use super::task::{Arm, Exclusion};
use super::trials::{BaselineTrials, TrialCounts};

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
            let arm = if without_guidance {
                Arm::WithoutSkill
            } else {
                Arm::WithSkill
            };
            for c in &mut case_outcome.cases {
                c.trial = Some(trial);
                c.arm = arm;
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
    if without_guidance && contaminated_at.is_some() {
        for case in &mut total.cases {
            case.exclusion = Some(Exclusion::Integrity);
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

pub(super) fn run_agent_with_redactor(
    spec: &AgentSpec,
    prompt: &str,
    root: &Path,
    redactor: crate::redaction::Redactor,
) -> WalkRun {
    let bin = match std::env::current_exe() {
        Ok(bin) => bin,
        Err(err) => {
            return WalkRun::new(
                true,
                ExecStatus::LaunchFailed,
                Some(format!("could not resolve harness binary for agent: {err}")),
            );
        }
    };
    // An isolated run executes through its verified executor; the wrapped
    // command is the only thing that differs from a trusted-local launch.
    let command_text = match &spec.executor {
        Some(template) => match super::agent_isolation::wrap(template, root, &spec.command) {
            Ok(wrapped) => wrapped,
            Err(err) => {
                return WalkRun::new(true, ExecStatus::LaunchFailed, Some(format!("{err:#}")));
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
        return WalkRun::new(
            true,
            ExecStatus::LaunchFailed,
            Some(format!("could not isolate agent client state: {err:#}")),
        );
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
            return WalkRun::new(
                true,
                ExecStatus::LaunchFailed,
                Some(format!("could not launch agent command: {err}")),
            );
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
    match failure {
        Some(detail) => WalkRun::new(true, status_of_failure(&detail), Some(detail)),
        None if captured.read_error => WalkRun::new(
            true,
            ExecStatus::InvalidEvidence,
            Some("agent output capture failed while reading a pipe".to_owned()),
        ),
        None => match captured.status {
            Some(status) if status.success() => WalkRun::new(true, ExecStatus::Ok, None),
            Some(_) => WalkRun::new(
                true,
                ExecStatus::NonzeroExit,
                Some(format!(
                    "agent command failed: {}",
                    stderr_tail(&captured.stderr)
                )),
            ),
            None => WalkRun::new(
                true,
                ExecStatus::Interrupted,
                Some("could not verify agent process exit".to_owned()),
            ),
        },
    }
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

#[cfg(test)]
#[path = "agent_run_tests.rs"]
mod tests;
