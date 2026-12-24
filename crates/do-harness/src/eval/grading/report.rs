//! Report types and verdicts for one skill's eval run.
//!
//! What a run measured lives here: the per-skill report, its fixture state, the
//! lift state, and the two gates that turn those into a verdict. Grading itself
//! stays in [`super`]; this module answers what a report *means*, which is why
//! the vacuous-run rule sits next to the lift-floor rule instead of in the
//! orchestrator that applies them.

use do_harness_types::{EvalDim, EvalMode};

use super::super::task::TaskReport;
use super::super::trials::TrialCounts;
use super::grade_outcome::CaseOutcome;

pub(in crate::eval) struct SkillReport {
    /// Execution mode this report was produced in.
    pub(in crate::eval) mode: EvalMode,
    pub(in crate::eval) gate_failed: bool,
    /// What the skill's fixture contributed to the run.
    pub(in crate::eval) fixture: FixtureState,
    pub(in crate::eval) line: String,
    pub(in crate::eval) pass_rate: Option<f64>,
    pub(in crate::eval) graded: u32,
    pub(in crate::eval) passed: u32,
    pub(in crate::eval) prompt: Option<String>,
    pub(in crate::eval) expected_outcome: Option<String>,
    /// With-skill minus without-skill pass rate in points; `None` when lift
    /// was not measured or either side graded nothing.
    pub(in crate::eval) lift: Option<f64>,
    /// The without-skill baseline regenerated its own guidance, so the
    /// subtraction would be meaningless. Reported distinctly from "not
    /// measured" because it is a fixture/executor defect to fix, not an
    /// absent measurement.
    pub(in crate::eval) lift_contaminated: bool,
    /// Typed outcome of the lift measurement attempt.
    pub(in crate::eval) lift_state: LiftState,
    /// Why the lift is not measurable, when the state is not `Measured`.
    pub(in crate::eval) lift_reason: Option<String>,
    pub(in crate::eval) without_pass_rate: Option<f64>,
    pub(in crate::eval) without_graded: u32,
    pub(in crate::eval) without_passed: u32,
    /// Per-dimension tallies with without-run passes merged in.
    pub(in crate::eval) dims: Vec<DimReport>,
    /// Per-case detail backing the failure lines and the JSON `cases` array.
    pub(in crate::eval) cases: Vec<CaseOutcome>,
    /// Per-case outcomes of the without-skill baseline.
    ///
    /// The aggregate baseline rate alone cannot answer a task-level question,
    /// so the per-case outcomes are retained, not just their sums (#807).
    pub(in crate::eval) without_cases: Vec<CaseOutcome>,
    /// Task-level success and pass@k for both arms; assembled once the
    /// baseline has run, `None` before that.
    pub(in crate::eval) task: Option<TaskReport>,
    /// Words in the installed `SKILL.md` plus `references/`.
    pub(in crate::eval) skill_words: i64,
    /// Executor wall time in seconds (walkthrough or agent runs).
    pub(in crate::eval) walk_secs: f64,
    /// Dataset-quality findings; empty when the fixture is well-formed.
    pub(in crate::eval) fixture_warnings: Vec<String>,
    /// With-skill trial accounting: requested, attempted and completed.
    pub(in crate::eval) trials: TrialCounts,
    /// Without-skill baseline trial accounting; `none()` when not measured.
    pub(in crate::eval) without_trials: TrialCounts,
    /// Fixture contract version and the origin of the sandbox's agent-visible
    /// inputs; `None` when no fixture parsed, so a gate failure never reports a
    /// declaration it never read (#805).
    pub(in crate::eval) fixture_inputs: Option<FixtureInputs>,
    /// Isolation policy this run executed under: requested and effective
    /// levels, the executor identity, the non-secret declaration digest, and
    /// the probe evidence of an isolated run (#805).
    pub(in crate::eval) isolation: crate::eval::agent_isolation::Policy,
}

/// Fixture contract version and the agent-visible input declaration behind it.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct FixtureInputs {
    /// Contract version the fixture declared (`1` when the key was absent).
    pub(in crate::eval) version: u32,
    /// `declared` when the fixture named its inputs, `derived` when the legacy
    /// contract inferred them from the skill's own text.
    pub(in crate::eval) source: &'static str,
    /// Declared entry count.
    pub(in crate::eval) declared: usize,
}

impl FixtureInputs {
    /// Summary of the policy resolved for a `version` fixture.
    pub(in crate::eval) fn new(version: u32, policy: &crate::eval_sandbox::InputPolicy) -> Self {
        FixtureInputs {
            version,
            source: policy.source(),
            declared: policy.declared(),
        }
    }
}

/// What the skill's fixture contributed to a run.
///
/// The three outcomes drive different verdicts — an absent fixture is reported
/// as `evals=none` and has nothing to grade, an unparsable fixture is a failed
/// input, and only a graded one is measured — so they are one value instead of
/// overlapping flags (see [`SkillReport::fixture`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::eval) enum FixtureState {
    /// A fixture parsed and was graded, possibly to zero assertions.
    #[default]
    Graded,
    /// The skill ships no `evals/`: nothing to grade by design.
    Absent,
    /// `evals/evals.json` exists but does not parse.
    Invalid,
}

impl FixtureState {
    /// The fixture never loaded, which is a failed input rather than an
    /// ungraded one.
    pub(in crate::eval) fn evals_invalid(self) -> bool {
        matches!(self, Self::Invalid)
    }

    /// The skill ships no fixture at all.
    pub(in crate::eval) fn evals_none(self) -> bool {
        matches!(self, Self::Absent)
    }
}

/// How a lift measurement ended for one skill run.
///
/// Nullable `lift` cannot distinguish "the baseline was deliberately skipped"
/// from "the baseline errored" or "it graded nothing", so a required floor used
/// to pass by omission. The state makes each outcome explicit and lets a
/// required gate fail closed with a stable reason code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::eval) enum LiftState {
    /// Both sides graded and the difference is meaningful.
    Measured,
    /// `--no-lift` was passed: an explicit opt-out, not a measurement.
    Disabled,
    /// A baseline was attempted but produced no comparable rate.
    Missing,
    /// The without-skill baseline regenerated its own guidance.
    Contaminated,
    /// The baseline run failed outright.
    Invalid,
    /// Lift was never applicable (the gate failed, or nothing was graded).
    NotApplicable,
}

impl LiftState {
    /// Stable machine-readable code for JSON and diagnostics.
    pub(in crate::eval) fn as_str(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Disabled => "disabled",
            Self::Missing => "missing",
            Self::Contaminated => "contaminated",
            Self::Invalid => "invalid",
            Self::NotApplicable => "not_applicable",
        }
    }
}

/// The message a required lift floor reports for `report`, or `None` when the
/// measurement satisfies it.
pub(in crate::eval) fn lift_floor_miss(report: &SkillReport, floor: f64) -> Option<String> {
    match (report.lift_state, report.lift) {
        (LiftState::Measured, Some(lift)) if lift < floor => {
            Some(format!("lift {lift:+.2} below blessed floor {floor:+.2}"))
        }
        (LiftState::Measured, Some(_)) => None,
        (state, _) => {
            let reason = report
                .lift_reason
                .as_deref()
                .unwrap_or("no measurement was recorded");
            Some(format!(
                "lift required but {} ({reason}); blessed floor {floor:+.2}",
                state.as_str()
            ))
        }
    }
}

/// The message a vacuous run reports, or `None` when it measured something.
///
/// A skill whose fixture parsed but graded no assertion, or graded assertions
/// and passed none of them, has produced no evidence that the guidance works:
/// either the walkthrough never ran or the assertions contradict the guide.
/// The suite already refuses a run that discovered no skill for the same
/// reason ("a suite of zero skills is not a pass"), so one vacuous skill is a
/// failed gate rather than a green run carrying a low rate (#928).
///
/// A skill that ships no `evals/` is not vacuous — there is no fixture to
/// grade — and is reported as `evals=none` instead. A failed structure gate or
/// an unparsable fixture is already failing, so it is never double-reported.
pub(in crate::eval) fn vacuous_miss(report: &SkillReport) -> Option<String> {
    if report.fixture != FixtureState::Graded || report.gate_failed {
        return None;
    }
    if report.graded == 0 {
        return Some("fixture graded zero assertions; an empty run is not a pass".to_owned());
    }
    if report.passed == 0 {
        return Some(format!(
            "0/{} assertions passed; a run that passes nothing is not a pass",
            report.graded
        ));
    }
    None
}

/// Per-dimension tally with the baseline merged in.
#[derive(Debug, Clone)]
pub(in crate::eval) struct DimReport {
    pub(in crate::eval) dim: EvalDim,
    pub(in crate::eval) graded: u32,
    pub(in crate::eval) passed: u32,
    pub(in crate::eval) without_passed: Option<u32>,
}

/// Empty report used as the base for early exits.
pub(in crate::eval) fn empty_report() -> SkillReport {
    SkillReport {
        mode: EvalMode::Deterministic,
        gate_failed: false,
        fixture: FixtureState::Graded,
        line: String::new(),
        pass_rate: None,
        graded: 0,
        passed: 0,
        prompt: None,
        expected_outcome: None,
        trials: TrialCounts::new(1),
        without_trials: TrialCounts::none(),
        lift: None,
        lift_contaminated: false,
        lift_state: LiftState::NotApplicable,
        lift_reason: None,
        without_pass_rate: None,
        without_graded: 0,
        without_passed: 0,
        dims: Vec::new(),
        cases: Vec::new(),
        without_cases: Vec::new(),
        task: None,
        skill_words: 0,
        walk_secs: 0.0,
        fixture_warnings: Vec::new(),
        fixture_inputs: None,
        isolation: crate::eval::agent_isolation::Policy::trusted_local(&[]),
    }
}

#[cfg(test)]
mod lift_floor_tests {
    #![allow(clippy::expect_used)]

    use super::{LiftState, SkillReport, empty_report, lift_floor_miss};

    fn report(state: LiftState, lift: Option<f64>, reason: Option<&str>) -> SkillReport {
        let mut report = empty_report();
        report.lift_state = state;
        report.lift = lift;
        report.lift_reason = reason.map(ToOwned::to_owned);
        report
    }

    #[test]
    fn measured_lift_at_or_above_the_floor_satisfies_it() {
        assert!(lift_floor_miss(&report(LiftState::Measured, Some(1.0), None), 0.5).is_none());
        assert!(lift_floor_miss(&report(LiftState::Measured, Some(0.5), None), 0.5).is_none());
    }

    #[test]
    fn measured_lift_below_the_floor_names_both_numbers() {
        let miss = lift_floor_miss(&report(LiftState::Measured, Some(0.25), None), 0.5)
            .expect("below the floor is a miss");
        assert!(
            miss.contains("lift +0.25 below blessed floor +0.50"),
            "{miss}"
        );
    }

    #[test]
    fn every_unmeasured_state_fails_a_required_floor_with_its_reason() {
        for (state, reason, needle) in [
            (LiftState::Disabled, None, "disabled"),
            (
                LiftState::Missing,
                Some("baseline graded zero assertions"),
                "graded zero assertions",
            ),
            (
                LiftState::Contaminated,
                Some("baseline regenerated its guidance"),
                "contaminated",
            ),
            (LiftState::Invalid, Some("baseline failed: boom"), "invalid"),
            (LiftState::NotApplicable, None, "not_applicable"),
        ] {
            let miss = lift_floor_miss(&report(state, None, reason), 0.5)
                .expect("an unmeasured lift cannot satisfy a required floor");
            assert!(miss.contains("lift required but"), "{state:?}: {miss}");
            assert!(miss.contains(needle), "{state:?}: {miss}");
        }
    }
}

#[cfg(test)]
mod vacuous_tests {
    #![allow(clippy::expect_used)]

    use super::{FixtureState, SkillReport, empty_report, vacuous_miss};

    fn graded(passed: u32, graded: u32) -> SkillReport {
        let mut report = empty_report();
        report.passed = passed;
        report.graded = graded;
        report.pass_rate = (graded > 0).then(|| f64::from(passed) / f64::from(graded));
        report
    }

    #[test]
    fn a_run_that_passes_none_of_its_assertions_is_a_miss() {
        let miss = vacuous_miss(&graded(0, 48)).expect("a zero-pass run is vacuous");
        assert!(miss.contains("0/48"), "{miss}");
    }

    #[test]
    fn a_fixture_that_graded_nothing_is_a_miss() {
        let miss = vacuous_miss(&graded(0, 0)).expect("an ungraded fixture is vacuous");
        assert!(miss.contains("graded zero assertions"), "{miss}");
    }

    #[test]
    fn a_run_with_one_passing_assertion_is_not_vacuous() {
        assert!(vacuous_miss(&graded(1, 48)).is_none());
        assert!(vacuous_miss(&graded(17, 17)).is_none());
    }

    #[test]
    fn a_skill_without_evals_is_never_vacuous() {
        let mut report = empty_report();
        report.fixture = FixtureState::Absent;
        assert!(
            vacuous_miss(&report).is_none(),
            "no fixture is not a fixture that graded nothing"
        );
    }

    #[test]
    fn an_already_failing_report_is_not_double_reported() {
        let mut gate = empty_report();
        gate.gate_failed = true;
        assert!(vacuous_miss(&gate).is_none());

        let mut invalid = empty_report();
        invalid.fixture = FixtureState::Invalid;
        assert!(vacuous_miss(&invalid).is_none());
    }
}
