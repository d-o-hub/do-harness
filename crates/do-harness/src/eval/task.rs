//! Task-level success, separate from assertion scores (`do-harness eval`).
//!
//! Assertion rates answer *how many checks passed*, which is not the same
//! question as *was the task done*: one failed functional check can be hidden
//! by dozens of passing nonfunctional ones. This module adds the second
//! question as its own contract, keyed by case, trial and arm, and leaves the
//! assertion rates, the per-dimension diagnostics and the blessed assertion
//! floors exactly as they were (#807).
//!
//! The unit is one trial of one case, so a case graded under repeated
//! `--trials` contributes independent attempts, while repair cycles inside a
//! single trajectory contribute none. Binary success is
//! [`TaskTrial::outcome`]: the executor's evidence is valid and every required
//! assertion passed; a case with no required assertion is ungraded rather than
//! successful, and an unknown execution status is neither a pass nor a failure.

mod pair;
mod passk;
mod render;
mod signals;
#[cfg(test)]
mod tests;

pub(in crate::eval) use pair::Pairing;
pub(in crate::eval) use render::{line_suffix, to_json};
pub(in crate::eval) use signals::SignalStats;

use std::collections::{BTreeMap, BTreeSet};

use crate::eval_walk::ExecStatus;

use self::passk::{mean, pass_at_k};

use super::grading::CaseOutcome;

/// Which arm a trial belongs to.
///
/// The arms are reported separately and never pooled: the baseline is the same
/// task without the guidance, so mixing its attempts into a success rate would
/// describe a task nobody ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::eval) enum Arm {
    /// The skill under test, guidance present.
    #[default]
    WithSkill,
    /// The same task with the guidance payload stripped.
    WithoutSkill,
}

impl Arm {
    /// Stable machine-readable code for JSON and diagnostics.
    pub(in crate::eval) const fn as_str(self) -> &'static str {
        match self {
            Self::WithSkill => "with_skill",
            Self::WithoutSkill => "without_skill",
        }
    }
}

/// Why a trial is kept out of the task denominators.
///
/// An exclusion is not a failure: it states that this attempt cannot answer the
/// task question at all, which is why it is reported with its reason instead of
/// being scored either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::eval) enum Exclusion {
    /// The trial or its baseline regenerated the stripped guidance (#805).
    Integrity,
    /// The fixture has no required assertion, so the task is not measurable.
    Unsupported,
}

impl Exclusion {
    /// Stable machine-readable code for JSON and diagnostics.
    pub(in crate::eval) const fn as_str(self) -> &'static str {
        match self {
            Self::Integrity => "integrity",
            Self::Unsupported => "unsupported",
        }
    }
}

/// The task-level reading of one trial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::eval) enum Outcome {
    /// The executor's evidence is valid and every required assertion passed.
    Success,
    /// A measured attempt that did not meet the success rule.
    Failure,
    /// Graded, but with no required assertion to decide the question.
    Ungraded,
    /// The execution status is unknown: neither a pass nor a failure.
    Missing,
    /// Carried an exclusion reason; not eligible for the denominators.
    Excluded,
}

impl Outcome {
    /// Whether this attempt is a measured observation of the task.
    pub(in crate::eval) const fn measured(self) -> bool {
        matches!(self, Self::Success | Self::Failure)
    }
}

/// One trial of one case, as the task report reads it.
///
/// The records are keyed by case and trial, and the arm and fixture version come
/// from the run that produced them, so two runs are comparable only when those
/// identities match. Every field is typed: no assertion text, no stderr, no
/// command line enters a record, which is what keeps the diagnostics bounded and
/// free of subject output (#807).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::eval) struct TaskTrial {
    /// Fixture case id.
    pub(in crate::eval) case: i64,
    /// 1-based repeat of that case within the arm.
    pub(in crate::eval) trial: usize,
    /// Arm that produced the attempt.
    pub(in crate::eval) arm: Arm,
    /// Typed execution status captured at the source.
    pub(in crate::eval) status: ExecStatus,
    /// Required assertions that graded.
    pub(in crate::eval) required: u32,
    /// Required assertions that passed.
    pub(in crate::eval) required_passed: u32,
    /// Optional diagnostic assertions that graded.
    pub(in crate::eval) optional: u32,
    /// Optional diagnostic assertions that passed.
    pub(in crate::eval) optional_passed: u32,
    /// Independently observed assertion mismatches.
    pub(in crate::eval) mismatches: u32,
    /// Why the attempt is not eligible, when it is not.
    pub(in crate::eval) exclusion: Option<Exclusion>,
}

impl TaskTrial {
    /// The task-level outcome of this attempt.
    pub(in crate::eval) fn outcome(self) -> Outcome {
        if self.exclusion.is_some() {
            return Outcome::Excluded;
        }
        if !self.status.known() {
            return Outcome::Missing;
        }
        if self.required == 0 {
            return Outcome::Ungraded;
        }
        if !self.status.clean() {
            return Outcome::Failure;
        }
        if self.required_passed == self.required {
            Outcome::Success
        } else {
            Outcome::Failure
        }
    }

    /// A record for an attempt whose execution status was never recorded.
    ///
    /// Legacy history lacks the typed status, and the absence is reported as
    /// [`Outcome::Missing`] rather than inferred as a clean execution.
    #[cfg(test)]
    pub(in crate::eval) fn legacy(case: i64, trial: usize, arm: Arm, required: u32) -> Self {
        TaskTrial {
            case,
            trial,
            arm,
            status: ExecStatus::Missing,
            required,
            required_passed: 0,
            optional: 0,
            optional_passed: 0,
            mismatches: 0,
            exclusion: None,
        }
    }

    /// The graded case this attempt came from.
    pub(in crate::eval) fn from_case(case: &CaseOutcome) -> Self {
        TaskTrial {
            case: case.id,
            trial: case.trial.unwrap_or(1),
            arm: case.arm,
            status: case.status,
            required: case.required,
            required_passed: case.required_passed,
            optional: case.optional,
            optional_passed: case.optional_passed,
            mismatches: case.mismatches,
            exclusion: case.exclusion,
        }
    }
}

/// One arm's task-level evidence.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct ArmTasks {
    /// Arm this evidence belongs to.
    pub(in crate::eval) arm: Arm,
    /// Distinct cases seen, including ungraded and excluded ones.
    pub(in crate::eval) cases: usize,
    /// Measured attempts (successes plus failures).
    pub(in crate::eval) attempts: usize,
    /// Attempts that met the success rule.
    pub(in crate::eval) successes: usize,
    /// Attempts that did not.
    pub(in crate::eval) failures: usize,
    /// Attempts with no required assertion to grade.
    pub(in crate::eval) ungraded: usize,
    /// Attempts whose execution status is unknown.
    pub(in crate::eval) missing: usize,
    /// Excluded attempts, by reason.
    pub(in crate::eval) excluded: Vec<ExclusionCount>,
    /// Success rate per repeat index, so a repeat that never succeeds is
    /// visible instead of being averaged away.
    pub(in crate::eval) per_trial: Vec<TrialSlice>,
    /// Mean per-task success rate: the pass@1 estimator.
    pub(in crate::eval) pass_at_1: Option<f64>,
    /// Mean per-task `1 - C(n-c,k)/C(n,k)` over the tasks with `n >= k`.
    pub(in crate::eval) pass_at_k: Option<f64>,
    /// Tasks with at least `k` measured attempts, the pass@k denominator.
    pub(in crate::eval) tasks_with_k: usize,
    /// Failure diagnostics, one row per observed signal.
    pub(in crate::eval) signals: Vec<SignalStats>,
}

/// One exclusion reason and how many attempts it removed.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct ExclusionCount {
    /// Reason code.
    pub(in crate::eval) exclusion: &'static str,
    /// Attempts removed for that reason.
    pub(in crate::eval) attempts: usize,
}

/// Success rate for one repeat index.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct TrialSlice {
    /// 1-based repeat index.
    pub(in crate::eval) trial: usize,
    /// Measured attempts at this index.
    pub(in crate::eval) attempts: usize,
    /// Attempts that succeeded at this index.
    pub(in crate::eval) successes: usize,
    /// `successes / attempts`.
    pub(in crate::eval) success_rate: Option<f64>,
}

/// One case and repeat an arm recorded more than once.
///
/// A duplicated identity is the same attempt recorded twice, not a second
/// observation, so it is counted once and reported here instead of being
/// averaged in or silently merged.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct Duplicate {
    /// Fixture case id.
    pub(in crate::eval) case: i64,
    /// 1-based repeat that appeared more than once.
    pub(in crate::eval) trial: usize,
    /// Arm that recorded it.
    pub(in crate::eval) arm: &'static str,
}

/// Task-level evidence for one skill run, both arms.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct TaskReport {
    /// Number of independent attempts pass@k is evaluated at.
    pub(in crate::eval) k: usize,
    /// Per-arm evidence, with the with-skill arm first.
    pub(in crate::eval) arms: Vec<ArmTasks>,
    /// Paired task lift; `None` when the baseline never ran.
    pub(in crate::eval) paired: Option<Pairing>,
    /// Identities an arm recorded more than once, and which therefore formed
    /// no pair.
    pub(in crate::eval) duplicates: Vec<Duplicate>,
}

impl TaskReport {
    /// Builds the report from both arms' graded cases.
    ///
    /// `without` is `None` when no baseline ran (`--no-lift`), which is why the
    /// paired section is absent rather than a measured zero. A duplicated
    /// identity rejects its pair and names itself; the measured attempts stay
    /// reportable either way.
    pub(in crate::eval) fn build(
        with: &[CaseOutcome],
        without: Option<&[CaseOutcome]>,
        k: usize,
    ) -> Self {
        let mut duplicates = Vec::new();
        let with_trials = trials_of(with, &mut duplicates);
        let k = k.max(1);
        let mut arms = vec![ArmTasks::build(&with_trials, k)];
        let paired = match without {
            Some(cases) => {
                let without_trials = trials_of(cases, &mut duplicates);
                arms.push(ArmTasks::build(&without_trials, k));
                let rejected: BTreeSet<i64> = duplicates.iter().map(|entry| entry.case).collect();
                Some(Pairing::build(&with_trials, &without_trials, &rejected))
            }
            None => None,
        };
        TaskReport {
            k,
            arms,
            paired,
            duplicates,
        }
    }

    /// Task evidence for `arm`, when that arm ran.
    pub(in crate::eval) fn arm(&self, arm: Arm) -> Option<&ArmTasks> {
        self.arms.iter().find(|entry| entry.arm == arm)
    }
}

/// Derives one record per graded case, in a deterministic order.
///
/// A repeated `(case, repeat)` identity inside one arm is recorded once: the
/// caller gets one observation and the duplicate is named for the report.
fn trials_of(cases: &[CaseOutcome], duplicates: &mut Vec<Duplicate>) -> Vec<TaskTrial> {
    let mut trials: Vec<TaskTrial> = cases.iter().map(TaskTrial::from_case).collect();
    trials.sort_by_key(|trial| (trial.case, trial.trial));
    let mut seen: BTreeSet<(i64, usize, &'static str)> = BTreeSet::new();
    let mut unique = Vec::with_capacity(trials.len());
    for trial in trials {
        if seen.insert((trial.case, trial.trial, trial.arm.as_str())) {
            unique.push(trial);
        } else {
            duplicates.push(Duplicate {
                case: trial.case,
                trial: trial.trial,
                arm: trial.arm.as_str(),
            });
        }
    }
    unique
}

impl ArmTasks {
    /// Aggregates one arm's trials.
    fn build(trials: &[TaskTrial], k: usize) -> Self {
        let mut seen_cases = BTreeSet::new();
        let mut excluded: BTreeMap<Exclusion, usize> = BTreeMap::new();
        let mut per_trial: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        let mut per_task: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
        let mut attempts = 0usize;
        let mut successes = 0usize;
        let mut failures = 0usize;
        let mut ungraded = 0usize;
        let mut missing = 0usize;
        for trial in trials {
            seen_cases.insert(trial.case);
            let outcome = trial.outcome();
            let success = outcome == Outcome::Success;
            match outcome {
                Outcome::Success => {
                    attempts += 1;
                    successes += 1;
                }
                Outcome::Failure => {
                    attempts += 1;
                    failures += 1;
                }
                Outcome::Ungraded => ungraded += 1,
                Outcome::Missing => missing += 1,
                Outcome::Excluded => {
                    let reason = trial.exclusion.unwrap_or(Exclusion::Unsupported);
                    *excluded.entry(reason).or_insert(0) += 1;
                }
            }
            if outcome.measured() {
                let entry = per_trial.entry(trial.trial).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += usize::from(success);
                let task = per_task.entry(trial.case).or_insert((0, 0));
                task.0 += 1;
                task.1 += usize::from(success);
            }
        }

        let pass_at_1 = mean(
            &per_task
                .values()
                .filter_map(|(n, c)| passk::rate(*c, *n))
                .collect::<Vec<_>>(),
        );
        let per_task_k: Vec<f64> = per_task
            .values()
            .filter(|(n, _)| *n >= k)
            .filter_map(|(n, c)| pass_at_k(*n, *c, k))
            .collect();
        ArmTasks {
            arm: trials.first().map_or(Arm::WithSkill, |trial| trial.arm),
            cases: seen_cases.len(),
            attempts,
            successes,
            failures,
            ungraded,
            missing,
            excluded: excluded
                .into_iter()
                .map(|(reason, count)| ExclusionCount {
                    exclusion: reason.as_str(),
                    attempts: count,
                })
                .collect(),
            per_trial: per_trial
                .into_iter()
                .map(|(trial, (attempts, successes))| TrialSlice {
                    trial,
                    attempts,
                    successes,
                    success_rate: passk::rate(successes, attempts),
                })
                .collect(),
            pass_at_1,
            pass_at_k: mean(&per_task_k),
            tasks_with_k: per_task.values().filter(|(n, _)| *n >= k).count(),
            signals: signals::stats(trials),
        }
    }
}
