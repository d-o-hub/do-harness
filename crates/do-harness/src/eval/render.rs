//! Text and JSON rendering for one skill's eval report.
//!
//! The run decides what happened; this module decides how it reads. Both
//! surfaces carry the same evidence — the text line's `inputs=` suffix and the
//! JSON `fixture_inputs` come from one report field, so a maintainer reading
//! either sees where the subject's readable inputs came from (#805).

use do_harness_types::EvalMode;

use super::grading::SkillReport;

/// Prints one line per failing assertion in text mode, so a sub-1.00 skill is
/// diagnosable without re-grading by hand; `--format json` carries the same
/// detail under `cases`.
pub(super) fn print_case_failures(name: &str, report: &SkillReport) {
    for case in &report.cases {
        for assertion in &case.assertions {
            if !assertion.passed {
                println!(
                    "{name}: CASE-FAIL: case {} ({}, {}): {} -> {}",
                    case.id,
                    case.kind.as_str(),
                    case.dim.as_str(),
                    assertion.spec,
                    assertion.reason
                );
            }
        }
    }
}

/// Appends lift, cost proxies, and the eval mode to the human-readable
/// report line once the baseline has been measured.
pub(super) fn finish_line(report: &mut SkillReport, mode: EvalMode) {
    if report.gate_failed || report.pass_rate.is_none() {
        return;
    }
    let lift = if report.lift_contaminated {
        // Distinct from `n/a`: the baseline ran but is unusable, which is a
        // defect in the fixture/executor rather than a missing measurement.
        "contaminated".to_owned()
    } else {
        report
            .lift
            .map_or_else(|| "n/a".to_owned(), |lift| format!("{lift:+.2}"))
    };
    let fixture = if report.fixture_warnings.is_empty() {
        "ok"
    } else {
        "warn"
    };
    // Where the subject's readable inputs came from: a fixture that declares
    // them is auditable from the line, and a legacy fixture still deriving them
    // from prose is visible as such (#805).
    let inputs = match &report.fixture_inputs {
        Some(inputs) if inputs.declared > 0 => {
            format!(" inputs={}:{}", inputs.source, inputs.declared)
        }
        Some(inputs) => format!(" inputs={}", inputs.source),
        None => String::new(),
    };
    // Reported as completed/requested so a shortfall is visible in the same
    // line a maintainer already reads: one observation can never print as N.
    let trials = report.trials;
    let trials_suffix = if trials.requested > 1 || !trials.complete() {
        format!(" trials={}/{}", trials.completed, trials.requested)
    } else {
        String::new()
    };
    // Task-level success rides on the same line as the assertion rate, so a
    // high assertion rate over a failed task is visible at a glance (#807).
    let task = report
        .task
        .as_ref()
        .map_or_else(String::new, super::task::line_suffix);
    report.line = format!(
        "{} lift={lift} words={} walk={:.1}s mode={mode}{trials_suffix} fixture={fixture}{inputs}{task}",
        report.line, report.skill_words, report.walk_secs
    );
}

/// Machine-readable eval report including mode, lift, dimensions, and cost.
pub(super) fn report_json(name: &str, report: &SkillReport, mode: EvalMode) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "mode": mode.as_str(),
        "line": report.line,
        "pass_rate": report.pass_rate,
        "trials": report.trials.completed,
        "trials_requested": report.trials.requested,
        "trials_attempted": report.trials.attempted,
        "without_trials": report.without_trials.completed,
        "without_trials_requested": report.without_trials.requested,
        "without_trials_attempted": report.without_trials.attempted,
        "graded": report.graded,
        "passed": report.passed,
        "gate_failed": report.gate_failed,
        "evals_invalid": report.fixture.evals_invalid(),
        "evals_none": report.fixture.evals_none(),
        "lift": report.lift,
        "lift_contaminated": report.lift_contaminated,
        "lift_state": report.lift_state.as_str(),
        "lift_reason": report.lift_reason,
        "isolation_level": report.isolation.effective,
        "isolation": &report.isolation,
        "without_pass_rate": report.without_pass_rate,
        "without_graded": report.without_graded,
        "without_passed": report.without_passed,
        "skill_words": report.skill_words,
        "walk_secs": report.walk_secs,
        "fixture_warnings": report.fixture_warnings,
        "fixture_inputs": report.fixture_inputs,
        "dims": report.dims.iter().map(|d| serde_json::json!({
            "dim": d.dim.as_str(),
            "graded": d.graded,
            "passed": d.passed,
            "without_passed": d.without_passed,
        })).collect::<Vec<_>>(),
        "cases": &report.cases,
        "without_cases": &report.without_cases,
        "task_success": report.task.as_ref().map(super::task::to_json),
    })
}
