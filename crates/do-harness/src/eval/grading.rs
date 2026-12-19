//! Evaluation JSON contracts, structure gating, and assertion grading.
//!
//! Two executors produce residue for the same fixture: the deterministic
//! `evals/walkthrough.sh` (one sandbox per skill) and, with
//! `eval --agent-cmd`, an external agent command (one sandbox per case; see
//! [`super::agent`]). Both grade through [`grade_skill`], so the assertion
//! DSL and dimension tallies stay identical across modes.
//!
//! Cases carry an optional `dim` (one of the five [`do_harness_types::EvalDim`]
//! wire names, defaulting to `effectiveness`) so results break down per
//! dimension instead of hiding behind the aggregate pass rate.

use std::io;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use do_harness_types::{EvalDim, EvalMode};

use super::fixture::EvalKind;
use super::gate::{GateVerdict, run_structure_gate};
use super::trials::TrialCounts;

mod grade_outcome;

pub(super) use grade_outcome::{CaseOutcome, GradeOutcome, grade_skill, single_case};

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SkillEvals {
    #[allow(dead_code)]
    pub(super) skill_name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub(super) version: Option<serde_json::Value>,
    /// Fixture contract version; an absent key is the legacy v1 contract, which
    /// derives the sandbox's agent-visible inputs instead of declaring them.
    #[serde(default = "super::fixture::default_fixture_version")]
    pub(super) fixture_version: u32,
    /// Repository-relative paths the evaluated subject may read. Only a v2
    /// fixture may declare any; see [`super::fixture::input_policy`].
    #[serde(default)]
    pub(super) agent_inputs: Vec<String>,
    pub(super) evals: Vec<EvalCase>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EvalCase {
    pub(super) id: i64,
    pub(super) prompt: String,
    pub(super) expected_output: String,
    #[allow(dead_code)]
    pub(super) files: Vec<String>,
    pub(super) assertions: Vec<String>,
    /// Scored dimension; untagged cases count as workflow effectiveness,
    /// preserving the pre-dimension meaning of the aggregate pass rate.
    #[serde(default)]
    pub(super) dim: EvalDim,
    /// Dataset intent of this case; see [`EvalKind`].
    #[serde(default)]
    pub(super) kind: EvalKind,
}

pub(super) struct SkillReport {
    /// Execution mode this report was produced in.
    pub(super) mode: EvalMode,
    pub(super) gate_failed: bool,
    /// The structure gate did not fail, but `evals/evals.json` does not parse.
    /// A fixture that never loaded is a failed input, not a skill that graded
    /// nothing, so the run must not report success.
    pub(super) evals_invalid: bool,
    pub(super) line: String,
    pub(super) pass_rate: Option<f64>,
    pub(super) graded: u32,
    pub(super) passed: u32,
    pub(super) prompt: Option<String>,
    pub(super) expected_outcome: Option<String>,
    /// With-skill minus without-skill pass rate in points; `None` when lift
    /// was not measured or either side graded nothing.
    pub(super) lift: Option<f64>,
    /// The without-skill baseline regenerated its own guidance, so the
    /// subtraction would be meaningless. Reported distinctly from "not
    /// measured" because it is a fixture/executor defect to fix, not an
    /// absent measurement.
    pub(super) lift_contaminated: bool,
    /// Typed outcome of the lift measurement attempt.
    pub(super) lift_state: LiftState,
    /// Why the lift is not measurable, when the state is not `Measured`.
    pub(super) lift_reason: Option<String>,
    pub(super) without_pass_rate: Option<f64>,
    pub(super) without_graded: u32,
    pub(super) without_passed: u32,
    /// Per-dimension tallies with without-run passes merged in.
    pub(super) dims: Vec<DimReport>,
    /// Per-case detail backing the failure lines and the JSON `cases` array.
    pub(super) cases: Vec<CaseOutcome>,
    /// Words in the installed `SKILL.md` plus `references/`.
    pub(super) skill_words: i64,
    /// Executor wall time in seconds (walkthrough or agent runs).
    pub(super) walk_secs: f64,
    /// Dataset-quality findings; empty when the fixture is well-formed.
    pub(super) fixture_warnings: Vec<String>,
    /// With-skill trial accounting: requested, attempted and completed.
    pub(super) trials: TrialCounts,
    /// Without-skill baseline trial accounting; `none()` when not measured.
    pub(super) without_trials: TrialCounts,
    /// Fixture contract version and the origin of the sandbox's agent-visible
    /// inputs; `None` when no fixture parsed, so a gate failure never reports a
    /// declaration it never read (#805).
    pub(super) fixture_inputs: Option<FixtureInputs>,
}

/// Fixture contract version and the agent-visible input declaration behind it.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct FixtureInputs {
    /// Contract version the fixture declared (`1` when the key was absent).
    pub(super) version: u32,
    /// `declared` when the fixture named its inputs, `derived` when the legacy
    /// contract inferred them from the skill's own text.
    pub(super) source: &'static str,
    /// Declared entry count.
    pub(super) declared: usize,
}

impl FixtureInputs {
    /// Summary of the policy resolved for a `version` fixture.
    pub(super) fn new(version: u32, policy: &crate::eval_sandbox::InputPolicy) -> Self {
        FixtureInputs {
            version,
            source: policy.source(),
            declared: policy.declared(),
        }
    }
}

/// How a lift measurement ended for one skill run.
///
/// Nullable `lift` cannot distinguish "the baseline was deliberately skipped"
/// from "the baseline errored" or "it graded nothing", so a required floor used
/// to pass by omission. The state makes each outcome explicit and lets a
/// required gate fail closed with a stable reason code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LiftState {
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
    pub(super) fn as_str(self) -> &'static str {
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
pub(super) fn lift_floor_miss(report: &SkillReport, floor: f64) -> Option<String> {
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

/// Per-dimension tally with the baseline merged in.
#[derive(Debug, Clone)]
pub(super) struct DimReport {
    pub(super) dim: EvalDim,
    pub(super) graded: u32,
    pub(super) passed: u32,
    pub(super) without_passed: Option<u32>,
}

/// Result of the Tier-1 structure gate plus fixture parsing.
pub(super) enum GateOutcome {
    /// Structure gate failed; eval is skipped (fail-closed).
    Failed(SkillReport),
    /// The skill ships no evals: nothing to grade.
    NoEvals(SkillReport),
    /// The fixture does not parse: nothing to grade.
    InvalidEvals(SkillReport),
    /// Ready to execute with the parsed fixture.
    Ready {
        structure: String,
        evals: SkillEvals,
    },
}

/// Runs `quick_validate.py` against `dir`, then parses `evals/evals.json`.
///
/// Both executors share this so gate failures, missing fixtures, and invalid
/// fixtures report identically.
pub(super) async fn gate_and_parse(
    dir: &Path,
    name: &str,
    gate_script: &Path,
) -> Result<GateOutcome> {
    let (verdict, gate_msg) = {
        let dir = dir.to_path_buf();
        let gate_script = gate_script.to_path_buf();
        tokio::task::spawn_blocking(move || run_structure_gate(&dir, &gate_script))
            .await
            .with_context(|| format!("structure gate task failed for '{name}'"))?
    };
    if verdict == GateVerdict::Fail {
        return Ok(GateOutcome::Failed(SkillReport {
            gate_failed: true,
            line: format!("{name}: structure=invalid: {gate_msg} evals=skipped"),
            ..empty_report()
        }));
    }
    let structure = match verdict {
        GateVerdict::Pass => "ok".to_owned(),
        GateVerdict::Unavailable => format!("unknown (gate unavailable: {gate_msg})"),
        GateVerdict::Fail => unreachable!("handled above"),
    };

    let evals_path = dir.join("evals/evals.json");
    let content = match tokio::fs::read_to_string(&evals_path).await {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let mut report = empty_report();
            report.line = format!("{name}: structure={structure} evals=none");
            return Ok(GateOutcome::NoEvals(report));
        }
        Err(err) => {
            return Err(err).with_context(|| format!("failed to read {}", evals_path.display()));
        }
    };
    match serde_json::from_str::<SkillEvals>(&content) {
        Ok(evals) => Ok(GateOutcome::Ready { structure, evals }),
        Err(err) => {
            let mut report = empty_report();
            report.evals_invalid = true;
            report.line = format!(
                "{name}: structure={structure} evals-invalid: {}",
                fixture_parse_error(&err)
            );
            Ok(GateOutcome::InvalidEvals(report))
        }
    }
}

/// Renders fixture parse errors without suggesting unsupported newer schemas.
fn fixture_parse_error(err: &serde_json::Error) -> String {
    let message = err.to_string();
    if message.contains("unknown field") {
        format!("{message}; remove the unsupported field or use the documented schema")
    } else {
        message
    }
}

/// Reads and parses a skill's `evals/evals.json`; `None` when absent.
pub(super) async fn load_evals(dir: &Path) -> Result<Option<SkillEvals>> {
    let evals_path = dir.join("evals/evals.json");
    let content = match tokio::fs::read_to_string(&evals_path).await {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(err).with_context(|| format!("failed to read {}", evals_path.display()));
        }
    };
    serde_json::from_str::<SkillEvals>(&content)
        .map(Some)
        .with_context(|| format!("failed to parse {}", evals_path.display()))
}

/// Empty report used as the base for early exits.
pub(super) fn empty_report() -> SkillReport {
    SkillReport {
        mode: EvalMode::Deterministic,
        gate_failed: false,
        evals_invalid: false,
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
        skill_words: 0,
        walk_secs: 0.0,
        fixture_warnings: Vec::new(),
        fixture_inputs: None,
    }
}

/// Grades `evals` with the guidance payload stripped (no structure gate:
/// `SKILL.md` is absent by design). The caller pairs this baseline with the
/// with-skill report to compute Skill Lift.
pub(super) async fn check_skill_without(
    root: &Path,
    dir: &Path,
    evals: &SkillEvals,
) -> Result<GradeOutcome> {
    let started = Instant::now();
    let walk = {
        let dir = dir.to_path_buf();
        let root = root.to_path_buf();
        tokio::task::spawn_blocking(move || crate::eval_walk::run_walkthrough(&dir, &root))
            .await
            .with_context(|| "without-skill walkthrough task failed")?
    };
    let mut outcome = grade_skill(evals, root, &walk).await?;
    outcome.walk_secs = started.elapsed().as_secs_f64();
    Ok(outcome)
}

/// Builds the report line and `SkillReport` from a graded outcome.
pub(super) fn report_from_outcome(
    name: &str,
    structure: &str,
    outcome: GradeOutcome,
    words: i64,
    fixture_warnings: Vec<String>,
) -> SkillReport {
    let line = match outcome.pass_rate {
        Some(rate) => format!(
            "{name}: structure={structure} evals={}/{} pass_rate={rate:.2}",
            outcome.passed, outcome.graded
        ),
        None => format!(
            "{name}: structure={structure} evals={}/{}",
            outcome.passed, outcome.graded
        ),
    };
    SkillReport {
        mode: EvalMode::Deterministic,
        gate_failed: false,
        evals_invalid: false,
        line,
        pass_rate: outcome.pass_rate,
        graded: outcome.graded,
        passed: outcome.passed,
        prompt: outcome.prompt,
        expected_outcome: outcome.expected_outcome,
        trials: TrialCounts::single(),
        without_trials: TrialCounts::none(),
        lift: None,
        lift_contaminated: false,
        lift_state: LiftState::NotApplicable,
        lift_reason: None,
        without_pass_rate: None,
        without_graded: 0,
        without_passed: 0,
        dims: outcome
            .dims
            .into_iter()
            .map(|d| DimReport {
                dim: d.dim,
                graded: d.graded,
                passed: d.passed,
                without_passed: None,
            })
            .collect(),
        cases: outcome.cases,
        skill_words: words,
        walk_secs: outcome.walk_secs,
        fixture_warnings,
        fixture_inputs: None,
    }
}

/// Report for a fixture that parsed but declares an unusable input set.
///
/// A fixture the harness refuses to build a workspace for graded nothing, so it
/// reports the invalid fixture and its reason instead of an empty pass.
pub(super) fn invalid_fixture(name: &str, structure: &str, reason: &str) -> SkillReport {
    let mut report = empty_report();
    report.evals_invalid = true;
    report.line = format!("{name}: structure={structure} evals-invalid: {reason}");
    report
}

/// Words in `SKILL.md` plus every `references/**/*.md`: the context the
/// skill costs whenever it loads.
pub(super) fn skill_words(dir: &Path) -> i64 {
    let mut words = 0i64;
    let body = std::fs::read_to_string(dir.join("SKILL.md")).unwrap_or_default();
    words =
        words.saturating_add(i64::try_from(body.split_whitespace().count()).unwrap_or(i64::MAX));
    let refs = dir.join("references");
    let mut stack = vec![refs];
    while let Some(top) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&top) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "md") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                words = words.saturating_add(
                    i64::try_from(text.split_whitespace().count()).unwrap_or(i64::MAX),
                );
            }
        }
    }
    words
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
