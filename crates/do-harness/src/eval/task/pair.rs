//! Paired task lift between the two arms.
//!
//! Lift is a paired difference over cases, in percentage points, because the
//! two arms ran the same tasks and only the guidance payload differed. The unit
//! of analysis is the case, not the attempt: repeated attempts of one case are
//! one cluster, so their variance is not mistaken for evidence of a population
//! effect (#807).
//!
//! A pair exists only when both arms measured the same case. A case present in
//! one arm and absent from the other is an asymmetric exclusion and is reported
//! as such, and a pair whose baseline was excluded for an integrity reason is
//! invalidated rather than silently compared.

use std::collections::{BTreeMap, BTreeSet};

use super::passk::{rate, sample_sd};
use super::{Arm, Outcome, TaskTrial};

/// Two-sided 95% normal quantile for the clustered interval.
const Z_95: f64 = 1.959_963_984_540_054;

/// Paired task lift between the with-skill and without-skill arms.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct Pairing {
    /// Cases measured in both arms.
    pub(in crate::eval) pairs: usize,
    /// Mean paired difference in percentage points.
    pub(in crate::eval) points: Option<f64>,
    /// Lower bound of the case-clustered 95% interval.
    pub(in crate::eval) ci_low: Option<f64>,
    /// Upper bound of the case-clustered 95% interval.
    pub(in crate::eval) ci_high: Option<f64>,
    /// How the interval was derived; there is no other mode yet.
    pub(in crate::eval) method: &'static str,
    /// Cases that could not be paired, with the reason.
    pub(in crate::eval) unpaired: Vec<Unpaired>,
}

/// A case that could not be paired, and why.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct Unpaired {
    /// Fixture case id.
    pub(in crate::eval) case: i64,
    /// Arm the case was measurable in, or the arm that excluded it.
    pub(in crate::eval) arm: &'static str,
    /// `missing`, `unmeasured` or an exclusion reason code.
    pub(in crate::eval) reason: &'static str,
}

/// Per-case attempt counts in one arm.
#[derive(Default)]
struct CaseTally {
    attempts: usize,
    successes: usize,
    exclusion: Option<&'static str>,
}

impl CaseTally {
    fn rate(&self) -> Option<f64> {
        rate(self.successes, self.attempts)
    }
}

/// Groups trials by case, in a deterministic order.
fn tally(trials: &[TaskTrial]) -> BTreeMap<i64, CaseTally> {
    let mut out: BTreeMap<i64, CaseTally> = BTreeMap::new();
    for trial in trials {
        let entry = out.entry(trial.case).or_default();
        match trial.outcome() {
            Outcome::Success => {
                entry.attempts += 1;
                entry.successes += 1;
            }
            Outcome::Failure => entry.attempts += 1,
            Outcome::Excluded => {
                if entry.exclusion.is_none() {
                    entry.exclusion = Some(
                        trial
                            .exclusion
                            .map_or("unsupported", super::Exclusion::as_str),
                    );
                }
            }
            Outcome::Ungraded | Outcome::Missing => {}
        }
    }
    out
}

impl Pairing {
    /// Builds the paired lift from both arms' trials.
    ///
    /// A `rejected` case recorded a duplicated identity, so it forms no pair:
    /// the report names the duplication, and the attempts it already measured
    /// stay reportable per arm.
    pub(in crate::eval) fn build(
        with: &[TaskTrial],
        without: &[TaskTrial],
        rejected: &BTreeSet<i64>,
    ) -> Self {
        let with_tally = tally(with);
        let without_tally = tally(without);
        let mut unpaired = Vec::new();
        let mut diffs: Vec<f64> = Vec::new();
        let cases: BTreeSet<i64> = with_tally
            .keys()
            .chain(without_tally.keys())
            .copied()
            .collect();
        for case in cases {
            let with_case = with_tally.get(&case);
            let without_case = without_tally.get(&case);
            let (Some(with_case), Some(without_case)) = (with_case, without_case) else {
                let (arm, tally) = if with_case.is_some() {
                    (Arm::WithSkill, with_case)
                } else {
                    (Arm::WithoutSkill, without_case)
                };
                unpaired.push(Unpaired {
                    case,
                    arm: arm.as_str(),
                    reason: tally.and_then(|entry| entry.exclusion).unwrap_or("missing"),
                });
                continue;
            };
            if rejected.contains(&case) {
                continue;
            }
            if let Some(reason) = with_case.exclusion.or(without_case.exclusion) {
                unpaired.push(Unpaired {
                    case,
                    arm: Arm::WithoutSkill.as_str(),
                    reason,
                });
                continue;
            }
            match (with_case.rate(), without_case.rate()) {
                (Some(with_rate), Some(without_rate)) => diffs.push(with_rate - without_rate),
                _ => unpaired.push(Unpaired {
                    case,
                    arm: Arm::WithSkill.as_str(),
                    reason: "unmeasured",
                }),
            }
        }
        let pairs = diffs.len();
        let points = mean_points(&diffs);
        let (ci_low, ci_high) = clustered_interval(&diffs);
        Pairing {
            pairs,
            points,
            ci_low,
            ci_high,
            method: "case_clustered_normal_95",
            unpaired,
        }
    }
}

/// Mean paired difference in percentage points.
#[must_use]
fn mean_points(diffs: &[f64]) -> Option<f64> {
    super::passk::mean(diffs).map(|mean| mean * 100.0)
}

/// Case-clustered 95% interval: `mean ± 1.96 · sd/√cases`.
///
/// One case is one cluster, so the interval answers "would this difference
/// replicate over tasks", not "over attempts". Fewer than two pairs carries no
/// spread, and an interval is then unavailable rather than zero-width.
#[must_use]
fn clustered_interval(diffs: &[f64]) -> (Option<f64>, Option<f64>) {
    let Some(mean) = super::passk::mean(diffs) else {
        return (None, None);
    };
    let Some(sd) = sample_sd(diffs) else {
        return (None, None);
    };
    #[allow(clippy::cast_precision_loss)]
    let clusters = diffs.len() as f64;
    let half_width = Z_95 * sd / clusters.sqrt() * 100.0;
    let points = mean * 100.0;
    (Some(points - half_width), Some(points + half_width))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::collections::BTreeSet;

    use super::Pairing;
    use crate::eval::task::{Arm, Exclusion, TaskTrial};
    use crate::eval_walk::ExecStatus;

    fn trial(case: i64, trial: usize, arm: Arm, status: ExecStatus, passed: bool) -> TaskTrial {
        TaskTrial {
            case,
            trial,
            arm,
            status,
            required: 1,
            required_passed: u32::from(passed),
            optional: 0,
            optional_passed: 0,
            mismatches: u32::from(!passed && status == ExecStatus::Ok),
            exclusion: None,
        }
    }

    #[test]
    fn a_rejected_case_forms_no_pair() {
        let with = vec![trial(1, 1, Arm::WithSkill, ExecStatus::Ok, true)];
        let without = vec![trial(1, 1, Arm::WithoutSkill, ExecStatus::Ok, false)];
        let rejected: BTreeSet<i64> = [1].into_iter().collect();
        let pairing = Pairing::build(&with, &without, &rejected);
        assert_eq!(pairing.pairs, 0);
        assert_eq!(pairing.points, None);
    }

    #[test]
    fn a_case_in_one_arm_only_is_reported_as_unpaired() {
        let with = vec![
            trial(1, 1, Arm::WithSkill, ExecStatus::Ok, true),
            trial(2, 1, Arm::WithSkill, ExecStatus::Ok, true),
        ];
        let without = vec![trial(1, 1, Arm::WithoutSkill, ExecStatus::Ok, false)];
        let pairing = Pairing::build(&with, &without, &BTreeSet::new());
        assert_eq!(pairing.pairs, 1);
        assert_eq!(pairing.unpaired.len(), 1);
        assert_eq!(pairing.unpaired[0].case, 2);
        assert_eq!(pairing.unpaired[0].reason, "missing");
        assert_eq!(pairing.points, Some(100.0));
        assert_eq!(pairing.ci_low, None, "one cluster carries no spread");
    }

    #[test]
    fn an_excluded_baseline_invalidates_the_pair() {
        let with = vec![trial(1, 1, Arm::WithSkill, ExecStatus::Ok, true)];
        let mut excluded = trial(1, 1, Arm::WithoutSkill, ExecStatus::Ok, true);
        excluded.exclusion = Some(Exclusion::Integrity);
        let pairing = Pairing::build(&with, &[excluded], &BTreeSet::new());
        assert_eq!(pairing.pairs, 0);
        assert_eq!(pairing.unpaired[0].reason, "integrity");
        assert_eq!(pairing.points, None);
    }

    #[test]
    fn repeated_attempts_are_one_cluster_not_many_tasks() {
        let with: Vec<TaskTrial> = (1..=4)
            .map(|trial| trial_at(1, trial, Arm::WithSkill, true))
            .collect();
        let without: Vec<TaskTrial> = (1..=4)
            .map(|trial| trial_at(1, trial, Arm::WithoutSkill, false))
            .collect();
        let pairing = Pairing::build(&with, &without, &BTreeSet::new());
        assert_eq!(pairing.pairs, 1, "four repeats of one case are one pair");
    }

    fn trial_at(case: i64, repeat: usize, arm: Arm, passed: bool) -> TaskTrial {
        trial(case, repeat, arm, ExecStatus::Ok, passed)
    }
}
