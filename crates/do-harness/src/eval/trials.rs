//! Repeated-trial execution for the deterministic eval arm.
//!
//! `eval --trials N` promises N independent observations per arm. The agent
//! arm always looped per case and trial; the deterministic arm ran the
//! walkthrough once and copied the requested count into the report, so one
//! observation could look like N. This module runs the deterministic arm (and
//! its without-skill baseline) N times, each in a fresh sandbox, and pools the
//! graded assertions so the reported rate is assertion-weighted across every
//! trial that actually ran.
//!
//! Accounting is explicit because the count is evidence: `requested` is what
//! the caller asked for, `attempted` counts executions started, and
//! `completed` counts executions that produced a graded outcome. A run that
//! cannot finish every requested trial therefore reports a deficit instead of
//! silently averaging fewer observations.

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};

use super::fixture::{AgentMode, fixture_diagnostics, input_policy};
use super::grading::{
    FixtureInputs, GateOutcome, GradeOutcome, SkillReport, check_skill_without, gate_and_parse,
    grade_skill, invalid_fixture, load_evals, report_from_outcome, skill_words,
};
use super::task::{Arm, Exclusion};
use crate::eval_sandbox::Sandbox;
use crate::eval_walk::run_walkthrough;

/// Requested, attempted and completed trial counts for one eval arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
pub(super) struct TrialCounts {
    /// Trials the caller asked for.
    pub(super) requested: usize,
    /// Trials whose execution started.
    pub(super) attempted: usize,
    /// Trials that produced a graded outcome.
    pub(super) completed: usize,
}

impl TrialCounts {
    /// Counts for an arm asked to run `requested` trials, none started yet.
    pub(super) fn new(requested: usize) -> Self {
        TrialCounts {
            requested,
            attempted: 0,
            completed: 0,
        }
    }

    /// Counts for an arm that was not requested at all.
    pub(super) fn none() -> Self {
        TrialCounts::default()
    }

    /// Counts for a single, completed trial.
    pub(super) fn single() -> Self {
        TrialCounts {
            requested: 1,
            attempted: 1,
            completed: 1,
        }
    }

    /// Whether every requested trial ran to a graded outcome.
    pub(super) fn complete(&self) -> bool {
        self.requested > 0 && self.completed == self.requested
    }
}

/// Outcome of running the without-skill baseline once per requested trial, by
/// either executor (the deterministic walkthrough or an external agent).
pub(super) struct BaselineTrials {
    /// Pooled grading across every completed trial.
    pub(super) outcome: GradeOutcome,
    /// Trial accounting for the baseline arm.
    pub(super) counts: TrialCounts,
    /// Where a trial re-created the guidance it was stripped of, as a locus
    /// (`trial 2`, `case 1 trial 3`). One rebuilt trial makes the whole arm
    /// unusable, so the subtraction is suppressed rather than averaged over a
    /// mixed set; `None` means every trial kept the payload stripped.
    pub(super) contaminated_at: Option<String>,
}

/// Runs the with-skill deterministic arm `trials` times, each in a fresh
/// sandbox, and pools the graded assertions.
///
/// The structure gate and fixture parse run once: they describe the fixture,
/// not an observation, and a gate failure is reported before any trial so the
/// counts show nothing ran.
pub(super) async fn check_skill_trials(
    real_root: &Path,
    entry: &Path,
    name: &str,
    gate_script: &Path,
    trials: usize,
) -> Result<(SkillReport, TrialCounts)> {
    check_subject_trials(real_root, entry, entry, name, gate_script, trials).await
}

/// Run the controller's fixture with a separately selected subject payload.
pub(super) async fn check_subject_trials(
    real_root: &Path,
    entry: &Path,
    subject: &Path,
    name: &str,
    gate_script: &Path,
    trials: usize,
) -> Result<(SkillReport, TrialCounts)> {
    let requested = trials.max(1);
    let mut counts = TrialCounts::new(requested);

    // The structure gate, the fixture and the walkthrough all come from the
    // controller's copy of the skill, never from the workspace the trial can
    // write to: `evals/` is not mirrored, and a grader that read its own
    // expectations out of a directory the subject can edit would grade
    // whatever the subject left there (#805).
    //
    // Both describe the fixture rather than an observation, so they resolve
    // once, before any trial: a refusal reports counts showing nothing ran.
    let (structure, suite) = match gate_and_parse(entry, name, gate_script).await? {
        GateOutcome::Ready { structure, evals } => (structure, evals),
        GateOutcome::Failed(report)
        | GateOutcome::NoEvals(report)
        | GateOutcome::InvalidEvals(report) => {
            let mut report = report;
            report.trials = counts;
            return Ok((report, counts));
        }
    };
    // The declaration decides what the subject may read, so an unusable one is
    // a fixture defect the run reports instead of building a workspace from it.
    let inputs = match input_policy(real_root, &suite) {
        Ok(policy) => policy,
        Err(err) => {
            let mut report = invalid_fixture(name, &structure, &format!("{err:#}"));
            report.trials = counts;
            return Ok((report, counts));
        }
    };
    let mut pooled = GradeOutcome::empty();

    for trial in 1..=requested {
        counts.attempted += 1;
        let sandbox = Sandbox::for_subject(real_root, entry, subject, name, &inputs)?;
        let root = sandbox.root().to_path_buf();

        let started = Instant::now();
        let walk = {
            let dir = entry.to_path_buf();
            let root = root.clone();
            tokio::task::spawn_blocking(move || run_walkthrough(&dir, &root))
                .await
                .with_context(|| format!("walkthrough task failed for '{name}' trial {trial}"))?
        };
        let mut outcome = grade_skill(&suite, &root, &walk).await?;
        outcome.walk_secs = started.elapsed().as_secs_f64();
        for case in &mut outcome.cases {
            case.trial = Some(trial);
            case.arm = Arm::WithSkill;
        }
        pooled.merge_case(outcome);
        counts.completed += 1;
        drop(sandbox);
    }

    let warnings = fixture_diagnostics(&suite, AgentMode::Deterministic);
    let mut report = report_from_outcome(name, &structure, pooled, skill_words(subject), warnings);
    report.lift = None;
    report.trials = counts;
    report.fixture_inputs = Some(FixtureInputs::new(suite.fixture_version, &inputs));
    Ok((report, counts))
}

/// Runs the without-skill baseline `trials` times, each in a fresh stripped
/// sandbox, and pools the graded assertions.
///
/// A trial whose sandbox regenerated the guidance it was stripped of still
/// counts as completed evidence but marks the whole baseline contaminated: the
/// score then measures a copy of the guidance, not its absence.
pub(super) async fn check_skill_without_trials(
    real_root: &Path,
    entry: &Path,
    name: &str,
    trials: usize,
) -> Result<BaselineTrials> {
    let requested = trials.max(1);
    let mut counts = TrialCounts::new(requested);
    let mut pooled = GradeOutcome::empty();
    let mut contaminated_at: Option<String> = None;
    // The baseline measures the same task as the with-skill arm, minus the
    // guidance, so it reads the same fixture and declares the same
    // agent-visible inputs: differences between the arms stay limited to the
    // payload under test (#805).
    let suite = load_evals(entry)
        .await?
        .ok_or_else(|| anyhow::anyhow!("no evals at {}", entry.display()))?;
    let inputs = input_policy(real_root, &suite)?;

    for trial in 1..=requested {
        counts.attempted += 1;
        let sandbox = Sandbox::for_skill(real_root, entry, name, &inputs)?;
        sandbox.strip_guidance(name)?;
        // The fixture and the walkthrough are the controller's, and only the
        // workspace is the sandbox: the baseline measures the same task the
        // with-skill arm ran, minus guidance, and `evals/` is not mirrored to
        // strip or read (#805).
        let mut outcome = check_skill_without(sandbox.root(), entry, &suite).await?;
        for case in &mut outcome.cases {
            case.trial = Some(trial);
            case.arm = Arm::WithoutSkill;
        }
        pooled.merge_case(outcome);
        if contaminated_at.is_none() && sandbox.guidance_present(name) {
            contaminated_at = Some(format!("trial {trial}"));
        }
        counts.completed += 1;
        drop(sandbox);
    }

    if contaminated_at.is_some() {
        // A baseline that regenerated the guidance it was stripped of is not a
        // baseline: every one of its attempts is excluded with the reason, so no
        // pair is formed from a copy of the payload under test (#805, #807).
        for case in &mut pooled.cases {
            case.exclusion = Some(Exclusion::Integrity);
        }
    }
    Ok(BaselineTrials {
        outcome: pooled,
        counts,
        contaminated_at,
    })
}
