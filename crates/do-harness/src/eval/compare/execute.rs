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

use super::super::grading::{CaseOutcome, load_evals};
use super::super::resolution::ResolvedSkill;
use super::super::task::{Outcome, TaskTrial};
use super::super::trials::check_skill_trials;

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
    /// Fixture cases in fixture order; empty when the fixture is unusable.
    pub(super) cases: Vec<CaseReading>,
    /// Actionable reason the fixture could not be executed, when it could not.
    pub(super) problem: Option<FixtureError>,
    /// Digest of the executed `evals.json`, so a report proves both revisions
    /// ran the same case set rather than two different ones.
    pub(super) case_set_sha: String,
    /// Digest of the executed `walkthrough.sh` (absent sentinel when the
    /// fixture ships none).
    pub(super) walkthrough_sha: String,
}

/// Executes `skill`'s frozen case set inside the snapshot rooted at `root`.
///
/// The structure gate, the fixture and the walkthrough come from the snapshot
/// under test, while the workspace the trial may write to is a fresh sandbox
/// (see [`crate::eval_sandbox`]): the caller's checkout and its working tree
/// stay untouched, and a root product skill never mirrors the repository into
/// the trial.
///
/// # Errors
///
/// Returns an error when the grader hashes cannot be read or the trial fails to
/// run. An unusable fixture is not an error here: it is reported as
/// [`Execution::problem`] so the caller can name it with its revision.
pub(super) async fn execute_skill(root: &Path, skill: &ResolvedSkill) -> Result<Execution> {
    let hashes = grader_hashes(&skill.dir).await?;
    let mut execution = Execution {
        cases: Vec::new(),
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
                skill.dir.display()
            )));
            return Ok(execution);
        }
    };
    if let Some(error) = duplicate_ids(&suite.evals) {
        execution.problem = Some(FixtureError::Invalid(error));
        return Ok(execution);
    }

    let gate_script = root
        .join(".agents/skills/skill-creator/scripts")
        .join("quick_validate.py");
    let (report, _counts) =
        check_skill_trials(root, &skill.dir, &skill.name, &gate_script, 1).await?;
    if report.gate_failed || report.fixture.evals_invalid() {
        execution.problem = Some(FixtureError::Invalid(format!(
            "skill '{}' did not execute: {}",
            skill.name,
            report.line.trim_end_matches(':')
        )));
        return Ok(execution);
    }

    let mut measured: BTreeMap<i64, CaseOutcome> = report
        .cases
        .into_iter()
        .map(|case| (case.id, case))
        .collect();
    execution.cases = suite
        .evals
        .iter()
        .map(|case| match measured.remove(&case.id) {
            Some(outcome) => reading(case.id, &outcome),
            None => CaseReading {
                id: case.id,
                passed: None,
                unmeasured: Some(Unmeasured::Unsupported),
            },
        })
        .collect();
    Ok(execution)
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
