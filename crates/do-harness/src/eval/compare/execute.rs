//! Deterministic per-case execution for `do-harness eval compare` (#884, #895).
//!
//! Pairing case identifiers only describes the shape of two fixtures. A
//! comparison is evidence only when both revisions actually ran the frozen
//! case set, because a case that passed and then failed is invisible in any
//! comparison of aggregate scores: one lost case and one recovered case leave
//! the pass rate unchanged.
//!
//! This module executes one deterministic trial of a resolved skill inside an
//! isolated snapshot and reads the task-level verdict per fixture case, using
//! the same success rule the ordinary run reports ([`TaskTrial::outcome`]):
//! the executor's evidence is valid and every required assertion passed. A case
//! that could not decide the task keeps its reason instead of being scored as a
//! pass, so an unsupported or unexecuted pair can never form a comparison.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;

use crate::eval_integrity::grader_hashes;
use crate::eval_sandbox::Sandbox;
use crate::eval_walk::run_walkthrough;

use super::super::fixture::input_policy;
use super::super::grading::{CaseOutcome, GradeOutcome, SkillEvals, grade_skill, load_evals};
use super::super::resolution::ResolvedSkill;
use super::super::task::{Outcome, TaskTrial};
use super::super::trials::check_subject_trials;

/// Why one revision of a skill carries no usable case set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FixtureError {
    /// The skill ships no `evals/evals.json` in this revision. A skill that
    /// gained or lost its fixture between revisions is a real difference to
    /// report, not a defect of the run.
    Absent,
    /// The fixture exists but cannot be executed as declared: it does not
    /// parse under this binary's schema, declares duplicate case ids, declares
    /// unusable inputs, or fails the structure gate. Nothing about the
    /// revision can be concluded from it.
    Invalid(String),
}

/// Why a fixture case carries no measured verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unmeasured {
    /// The case grades no required assertion, so nothing decides the task.
    Unsupported,
    /// The executor never reported a known status: neither a pass nor a fail.
    Unexecuted,
    /// The trial was excluded, for example because it re-created stripped
    /// guidance, so it is not an observation of the task.
    Excluded,
}

impl Unmeasured {
    /// Stable machine-readable code for the JSON report.
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::Unexecuted => "unexecuted",
            Self::Excluded => "excluded",
        }
    }
}

/// One fixture case as one revision executed it.
#[derive(Debug, Clone, Copy)]
pub(super) struct CaseReading {
    /// Fixture case id: the stable pairing key across revisions.
    pub(super) id: i64,
    /// `Some(true)`/`Some(false)` when the case was measured in this revision.
    pub(super) passed: Option<bool>,
    /// Why the case carries no verdict, when it does not.
    pub(super) unmeasured: Option<Unmeasured>,
}

/// One revision's execution of a skill's frozen case set.
#[derive(Debug, Clone)]
pub(super) struct Execution {
    pub(super) subject_sha: String,
    pub(super) attempts: usize,
    pub(super) cases: Vec<CaseReading>,
    /// Actionable reason the fixture could not be executed, when it could not.
    pub(super) problem: Option<FixtureError>,
    /// Digest of the declared `evals.json`.
    pub(super) case_set_sha: String,
    /// Digest of the declared `walkthrough.sh` (absent sentinel when the
    /// fixture ships none).
    pub(super) walkthrough_sha: String,
}

/// Inventory both fixtures before launching any walkthrough.
pub(super) async fn inspect_skill(skill: &ResolvedSkill) -> Result<Execution> {
    let hashes = grader_hashes(&skill.dir).await?;
    let mut execution = Execution {
        cases: Vec::new(),
        subject_sha: super::super::identity::subject_digest(&skill.dir).await?,
        attempts: 0,
        problem: None,
        case_set_sha: hashes.specs_sha,
        walkthrough_sha: hashes.walkthrough_sha,
    };

    let suite = match load_evals(&skill.dir).await {
        Ok(Some(suite)) => suite,
        Ok(None) => {
            execution.problem = Some(FixtureError::Absent);
            return Ok(execution);
        }
        Err(err) => {
            execution.problem = Some(FixtureError::Invalid(format!(
                "evals/evals.json in '{}' does not parse: {err:#}",
                skill.name
            )));
            return Ok(execution);
        }
    };
    if let Some(error) = duplicate_ids(&suite.evals) {
        execution.problem = Some(FixtureError::Invalid(error));
        return Ok(execution);
    }

    execution.cases = suite
        .evals
        .iter()
        .map(|case| CaseReading {
            id: case.id,
            passed: None,
            unmeasured: Some(Unmeasured::Unexecuted),
        })
        .collect();
    Ok(execution)
}

/// Measure only established IDs. A proposed ID has no reviewed assertion.
pub(super) async fn measure(
    root: &Path,
    controller: &ResolvedSkill,
    skill: &ResolvedSkill,
    execution: &mut Execution,
) -> Result<()> {
    let gate_script = root
        .join(".agents/skills/skill-creator/scripts")
        .join("quick_validate.py");
    let (report, counts) = check_subject_trials(
        root,
        &controller.dir,
        &skill.dir,
        &skill.name,
        &gate_script,
        1,
    )
    .await?;
    execution.attempts = counts.attempted;
    if report.gate_failed || report.fixture.evals_invalid() {
        return Err(super::usage_error(format!(
            "skill '{}' did not execute: {}",
            skill.name,
            report.line.trim_end_matches(':')
        )));
    }
    let mut measured: BTreeMap<i64, CaseOutcome> = report
        .cases
        .into_iter()
        .map(|case| (case.id, case))
        .collect();
    for case in &mut execution.cases {
        if let Some(outcome) = measured.remove(&case.id) {
            *case = reading(case.id, &outcome);
        } else {
            case.unmeasured = Some(Unmeasured::Unsupported);
        }
    }
    Ok(())
}

/// Replays a grader-only change from retained evidence (#884).
///
/// When the subject (guidance) is byte-identical between revisions but the
/// grader (evals.json assertions or walkthrough.sh) changed, a direct score
/// comparison is meaningless: the two sides would run different graders. This
/// function executes the trusted base walkthrough exactly once inside an
/// isolated sandbox, retains the resulting workspace state and typed executor
/// status, and grades that same evidence under both revisions' assertion
/// specs. The head walkthrough is never executed: it is candidate-controlled
/// code, and running it as trusted code would let the change under review
/// manufacture its own evidence.
///
/// On success, `base_exec.cases` and `head_exec.cases` carry the case readings
/// from grading the same retained workspace under the base and head assertion
/// specs respectively. `base_exec.attempts` is 1 (the base walkthrough ran
/// once); `head_exec.attempts` is 0 (the head walkthrough never executed).
///
/// Returns `Err(reason)` when the replay cannot proceed safely. The caller
/// preserves the safe inconclusive fallback with that specific reason.
pub(super) async fn replay_grader_only(
    root: &Path,
    base_skill: &ResolvedSkill,
    head_skill: &ResolvedSkill,
    base_exec: &mut Execution,
    head_exec: &mut Execution,
) -> std::result::Result<(), String> {
    // Both fixtures were already validated by `inspect_skill` (parseable, no
    // duplicate ids, identical case id sets). Load them here for grading.
    let base_suite = load_evals(&base_skill.dir)
        .await
        .map_err(|err| format!("base fixture does not parse: {err:#}"))?
        .ok_or_else(|| "base fixture ships no evals/evals.json".to_owned())?;
    let head_suite = load_evals(&head_skill.dir)
        .await
        .map_err(|err| format!("head fixture does not parse: {err:#}"))?
        .ok_or_else(|| "head fixture ships no evals/evals.json".to_owned())?;

    // The input policy comes from the base (trusted) fixture.
    let inputs = input_policy(root, &base_suite)
        .map_err(|err| format!("base fixture declares unusable inputs: {err:#}"))?;

    // Build the sandbox with base as both controller and subject. The subject
    // is byte-identical between revisions (the caller verified subject_sha),
    // so base's subject is the same evidence head's subject would produce.
    let sandbox = Sandbox::for_subject(
        root,
        &base_skill.dir,
        &base_skill.dir,
        &base_skill.name,
        &inputs,
    )
    .map_err(|err| format!("cannot build replay sandbox: {err:#}"))?;
    let workspace = sandbox.root().to_path_buf();

    // Execute the trusted base walkthrough exactly once. The head walkthrough
    // is never run.
    let walk = {
        let dir = base_skill.dir.clone();
        let ws = workspace.clone();
        tokio::task::spawn_blocking(move || run_walkthrough(&dir, &ws))
            .await
            .map_err(|err| format!("walkthrough task failed: {err:#}"))?
    };

    // Grade the retained workspace under both graders. Only the assertion
    // specs (data) from the head fixture are used; its walkthrough.sh (code)
    // is never executed.
    let base_outcome = grade_skill(&base_suite, &workspace, &walk)
        .await
        .map_err(|err| format!("grading under base fixture failed: {err:#}"))?;
    let head_outcome = grade_skill(&head_suite, &workspace, &walk)
        .await
        .map_err(|err| format!("grading under head fixture failed: {err:#}"))?;

    // Populate the case readings. Cases declared in a fixture but not graded
    // (no graded assertions) are marked unsupported.
    base_exec.cases = readings_from(&base_suite, &base_outcome);
    head_exec.cases = readings_from(&head_suite, &head_outcome);
    base_exec.attempts = 1;
    head_exec.attempts = 0;

    drop(sandbox);
    Ok(())
}

/// Converts a graded outcome into case readings for every case the fixture
/// declares. A declared case that graded no assertion is unsupported: nothing
/// decides its task.
fn readings_from(suite: &SkillEvals, outcome: &GradeOutcome) -> Vec<CaseReading> {
    suite
        .evals
        .iter()
        .map(|case| {
            outcome
                .cases
                .iter()
                .find(|graded| graded.id == case.id)
                .map_or(
                    CaseReading {
                        id: case.id,
                        passed: None,
                        unmeasured: Some(Unmeasured::Unsupported),
                    },
                    |graded| reading(case.id, graded),
                )
        })
        .collect()
}

/// Reads one graded case through the task-success rule.
fn reading(id: i64, outcome: &CaseOutcome) -> CaseReading {
    let outcome = TaskTrial::from_case(outcome).outcome();
    let (passed, unmeasured) = match outcome {
        Outcome::Success => (Some(true), None),
        Outcome::Failure => (Some(false), None),
        Outcome::Ungraded => (None, Some(Unmeasured::Unsupported)),
        Outcome::Missing => (None, Some(Unmeasured::Unexecuted)),
        Outcome::Excluded => (None, Some(Unmeasured::Excluded)),
    };
    CaseReading {
        id,
        passed,
        unmeasured,
    }
}

/// Names the first case id that appears more than once in a fixture.
///
/// A duplicated id is not a second case to compare: two different cases would
/// pair under one key, so the fixture cannot identify what a verdict belongs
/// to.
fn duplicate_ids(cases: &[super::super::grading::EvalCase]) -> Option<String> {
    let mut seen = BTreeSet::new();
    for case in cases {
        if !seen.insert(case.id) {
            return Some(format!(
                "eval case id {} appears more than once, so a verdict cannot be attributed to one case",
                case.id
            ));
        }
    }
    None
}
