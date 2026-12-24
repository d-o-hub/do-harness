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
mod report;

pub(super) use grade_outcome::{CaseOutcome, GradeOutcome, grade_skill, single_case};
pub(super) use report::{
    DimReport, FixtureInputs, FixtureState, LiftState, SkillReport, empty_report, lift_floor_miss,
    vacuous_miss,
};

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
    /// Assertion specs that are optional diagnostics.
    ///
    /// Every assertion is required by default, and required assertions decide
    /// binary task success. A fixture opts an assertion out explicitly here,
    /// naming the spec verbatim, so an optional check can never be inferred
    /// from its shape (#807).
    #[serde(default)]
    pub(super) optional_assertions: Vec<String>,
}

impl EvalCase {
    /// Whether `spec` must pass for this case's task to count as succeeded.
    pub(super) fn requires(&self, spec: &str) -> bool {
        !self
            .optional_assertions
            .iter()
            .any(|optional| optional == spec)
    }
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
            report.fixture = FixtureState::Absent;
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
            report.fixture = FixtureState::Invalid;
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
        fixture: FixtureState::Graded,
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
        without_cases: Vec::new(),
        task: None,
        skill_words: words,
        walk_secs: outcome.walk_secs,
        fixture_warnings,
        fixture_inputs: None,
        isolation: crate::eval::agent_isolation::Policy::trusted_local(&[]),
    }
}

/// Report for a fixture that parsed but declares an unusable input set.
///
/// A fixture the harness refuses to build a workspace for graded nothing, so it
/// reports the invalid fixture and its reason instead of an empty pass.
pub(super) fn invalid_fixture(name: &str, structure: &str, reason: &str) -> SkillReport {
    let mut report = empty_report();
    report.fixture = FixtureState::Invalid;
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
