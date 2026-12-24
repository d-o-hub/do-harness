//! Failure diagnostics for the same trial records.
//!
//! `grade_skill` fails every graded assertion when the executor itself failed,
//! which keeps the scoring contract but makes one timeout on a ten-assertion
//! case look like ten defects. This module counts the underlying execution
//! event once, under a bounded reason code, and leaves the assertion verdicts
//! untouched (#807).
//!
//! Signals overlap by construction, so they are never summed into a failure
//! total: each row reports the attempts that carried it, the distinct cases
//! behind them, and the eligible totals it is a fraction of. Texts — stdout,
//! stderr, commands — never enter a row, which keeps the diagnostics
//! deterministic and free of subject output.

use crate::eval_walk::ExecStatus;

use super::{Outcome, TaskTrial};

/// Bounded reason code for a failed or unknown attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::eval) enum Signal {
    /// The attempt carries no execution status at all (legacy or interrupted).
    MissingEvidence,
    /// The executor exceeded its wall-clock bound.
    Timeout,
    /// The executor could not be started.
    LaunchFailed,
    /// The executor ran and exited non-zero.
    NonzeroExit,
    /// The executor was killed, or its exit could not be verified.
    Interrupted,
    /// The executor ran but its evidence is unusable.
    InvalidEvidence,
    /// An executed check actually failed.
    AssertionMismatch,
}

impl Signal {
    /// Every signal in canonical report order.
    pub(in crate::eval) const ALL: [Signal; 7] = [
        Signal::MissingEvidence,
        Signal::Timeout,
        Signal::LaunchFailed,
        Signal::NonzeroExit,
        Signal::Interrupted,
        Signal::InvalidEvidence,
        Signal::AssertionMismatch,
    ];

    /// Stable machine-readable code shared by JSON output and diagnostics.
    pub(in crate::eval) const fn as_str(self) -> &'static str {
        match self {
            Self::MissingEvidence => "missing_evidence",
            Self::Timeout => "timeout",
            Self::LaunchFailed => "launch_failed",
            Self::NonzeroExit => "nonzero_exit",
            Self::Interrupted => "interrupted",
            Self::InvalidEvidence => "invalid_evidence",
            Self::AssertionMismatch => "assertion_mismatch",
        }
    }
}

impl TaskTrial {
    /// The signals this attempt carries.
    ///
    /// An excluded attempt carries none: it is not evidence that anything
    /// failed. A failed executor yields exactly its execution signal and no
    /// assertion mismatch, because those assertion failures were synthesized.
    pub(in crate::eval) fn signals(self) -> Vec<Signal> {
        if self.exclusion.is_some() {
            return Vec::new();
        }
        match self.status {
            ExecStatus::Missing => vec![Signal::MissingEvidence],
            ExecStatus::Skipped | ExecStatus::Ok => {
                if self.mismatches > 0 {
                    vec![Signal::AssertionMismatch]
                } else {
                    Vec::new()
                }
            }
            ExecStatus::Timeout => vec![Signal::Timeout],
            ExecStatus::LaunchFailed => vec![Signal::LaunchFailed],
            ExecStatus::NonzeroExit => vec![Signal::NonzeroExit],
            ExecStatus::Interrupted => vec![Signal::Interrupted],
            ExecStatus::InvalidEvidence => vec![Signal::InvalidEvidence],
        }
    }
}

/// One signal's coverage within an arm.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct SignalStats {
    /// Reason code.
    pub(in crate::eval) signal: &'static str,
    /// Attempts carrying the signal, each counted once.
    pub(in crate::eval) attempts: usize,
    /// Distinct cases behind those attempts.
    pub(in crate::eval) cases: usize,
    /// Measured attempts in the arm, the attempt denominator.
    pub(in crate::eval) attempts_total: usize,
    /// Distinct cases with a measured attempt, the case denominator.
    pub(in crate::eval) cases_total: usize,
    /// Attempts carrying the signal that still succeeded.
    pub(in crate::eval) successes: usize,
}

#[derive(Default)]
struct Tally {
    attempts: usize,
    cases: std::collections::BTreeSet<i64>,
    successes: usize,
}

/// Per-signal coverage for `trials`, in canonical order, empty rows omitted.
pub(in crate::eval) fn stats(trials: &[TaskTrial]) -> Vec<SignalStats> {
    let mut rows: Vec<Tally> = (0..Signal::ALL.len()).map(|_| Tally::default()).collect();
    let mut attempts_total = 0usize;
    let mut cases_total = std::collections::BTreeSet::new();
    for trial in trials {
        let outcome = trial.outcome();
        if outcome.measured() {
            attempts_total += 1;
            cases_total.insert(trial.case);
        }
        for signal in trial.signals() {
            let Some(index) = Signal::ALL
                .iter()
                .position(|candidate| *candidate == signal)
            else {
                continue;
            };
            let row = &mut rows[index];
            row.attempts += 1;
            row.cases.insert(trial.case);
            if outcome == Outcome::Success {
                row.successes += 1;
            }
        }
    }
    let mut out = Vec::new();
    for (index, tally) in rows.into_iter().enumerate() {
        if tally.attempts == 0 {
            continue;
        }
        out.push(SignalStats {
            signal: Signal::ALL[index].as_str(),
            attempts: tally.attempts,
            cases: tally.cases.len(),
            attempts_total,
            cases_total: cases_total.len(),
            successes: tally.successes,
        });
    }
    out
}
