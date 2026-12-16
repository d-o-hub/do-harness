//! `do-harness helpers ci-workflow-costs`: the CI workflow cost report,
//! natively.
//!
//! This is the Rust implementation of `scripts/ci_workflow_costs.py`, which is
//! retired with it: a Python copy of the report is a portability defect for an
//! adopter whose only interpreter is the shipped binary. The report is a pure
//! function of the baseline dataset (`plans/ci-workflow-costs.json` by
//! default): it reads no clock, network, or runner state, so `--check` and
//! `--format json` are reproducible on every platform.
//!
//! The report never claims durable DORA history: every number comes from the
//! recorded baseline, and the projection is labelled as one.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::helpers::HelperError;
use crate::report::Format;

/// The repository-relative baseline the sensor reads when `--baseline` is
/// absent.
pub const DEFAULT_BASELINE: &str = "plans/ci-workflow-costs.json";

/// The provenance sentence every report carries: baselines are recorded from
/// ephemeral runners, so nothing here is durable history.
pub const DISCLAIMER: &str = "This report records workflow step timing and cost baselines from CI runners. It does not claim durable DORA history from ephemeral runner-local state.";

/// Metric kinds: a projection is not a measurement, and only a measurement may
/// count toward measured savings.
const HISTORICAL_ESTIMATE: &str = "historical_estimate";

/// Runner label recorded for a job that declares none, matching the retired
/// script.
const UNKNOWN_RUNNER: &str = "unknown";

/// Decimal places the savings percentage keeps.
const PERCENTAGE_SCALE: f64 = 10.0;

/// Reads and validates the baseline dataset.
///
/// # Errors
///
/// A missing file, unparseable JSON, or a dataset without the two tables the
/// report is built from. The message names the dataset, because a sensor that
/// fails must say which input it could not use.
fn load_baseline(path: &Path) -> Result<Value, String> {
    let body = std::fs::read_to_string(path)
        .map_err(|_| format!("Baseline dataset file not found: {}", path.display()))?;
    let data: Value = serde_json::from_str(&body)
        .map_err(|error| format!("Invalid JSON in {}: {error}", path.display()))?;
    let valid =
        data.get("baseline_metrics").is_some() && data.get("top_cost_contributors").is_some();
    if !valid {
        return Err(format!("Invalid baseline schema in {}", path.display()));
    }
    Ok(data)
}

/// Reads an object field, treating a missing or non-object value as empty.
fn object(value: &Value, key: &str) -> Map<String, Value> {
    value
        .get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// Reads an array field, treating a missing or non-array value as empty.
fn array(value: &Value, key: &str) -> Vec<Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Reads a non-negative integer field; absent or non-numeric reads as `0`, and
/// a negative value is taken as written so `--check` can refuse it.
fn seconds(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(0)
}

/// Rounds to one decimal, the precision the retired script printed.
fn round_one(value: f64) -> f64 {
    (value * PERCENTAGE_SCALE).round() / PERCENTAGE_SCALE
}

/// Summarises each workflow's jobs and returns the baseline total alongside
/// them.
fn workflow_summaries(baseline_metrics: &Map<String, Value>) -> (i64, Map<String, Value>) {
    let mut total_baseline: i64 = 0;
    let mut workflows = Map::new();
    for (workflow, spec) in baseline_metrics {
        let jobs = object(spec, "jobs");
        let mut workflow_total: i64 = 0;
        let mut jobs_summary = Map::new();
        for (job, detail) in &jobs {
            let duration = seconds(detail, "median_duration_seconds");
            workflow_total += duration;
            let mut summary = Map::new();
            summary.insert(
                "runner".to_owned(),
                detail
                    .get("runner")
                    .cloned()
                    .unwrap_or_else(|| Value::String(UNKNOWN_RUNNER.to_owned())),
            );
            summary.insert("median_duration_seconds".to_owned(), Value::from(duration));
            summary.insert(
                "steps_count".to_owned(),
                Value::from(u64::try_from(object(detail, "steps").len()).unwrap_or(0)),
            );
            jobs_summary.insert(job.clone(), Value::Object(summary));
        }
        let mut entry = Map::new();
        entry.insert(
            "total_median_duration_seconds".to_owned(),
            Value::from(workflow_total),
        );
        entry.insert("jobs".to_owned(), Value::Object(jobs_summary));
        workflows.insert(workflow.clone(), Value::Object(entry));
        total_baseline += workflow_total;
    }
    (total_baseline, workflows)
}

/// Splits the recorded optimizations into the projected and the measured
/// totals: only a declared measurement counts as measured.
fn savings_totals(optimizations: &[Value]) -> (i64, i64) {
    let mut total_estimated: i64 = 0;
    let mut total_measured: i64 = 0;
    for opt in optimizations {
        let kind = opt
            .get("metric_kind")
            .and_then(Value::as_str)
            .unwrap_or(HISTORICAL_ESTIMATE);
        let estimated = seconds(opt, "estimated_savings_seconds");
        let measured = seconds(opt, "measured_savings_seconds");
        if kind == HISTORICAL_ESTIMATE || estimated > 0 {
            total_estimated += estimated;
        }
        if kind != HISTORICAL_ESTIMATE && measured > 0 {
            total_measured += measured;
        }
    }
    (total_estimated, total_measured)
}

/// The savings percentage, rounded as the retired script printed it.
fn savings_percentage(total_baseline: i64, total_estimated: i64) -> f64 {
    if total_baseline <= 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    round_one(total_estimated as f64 / total_baseline as f64 * 100.0)
}

/// Builds the report from the baseline dataset.
///
/// The shape is the one adopters and CI already parse: totals, per-workflow
/// summaries, the contributors and optimizations as recorded, and the retained
/// checks matrix. Measured savings count only runs that declare a measurement;
/// everything else contributes to the projection.
#[must_use]
pub fn report_for(data: &Value) -> Value {
    let (total_baseline, workflows) = workflow_summaries(&object(data, "baseline_metrics"));
    let proven_optimizations = array(data, "proven_optimizations");
    let (total_estimated, total_measured) = savings_totals(&proven_optimizations);

    let mut report = Map::new();
    report.insert(
        "disclaimer".to_owned(),
        Value::String(DISCLAIMER.to_owned()),
    );
    report.insert(
        "sample_metadata".to_owned(),
        data.get("sample_metadata").cloned().unwrap_or(Value::Null),
    );
    report.insert(
        "total_baseline_duration_seconds".to_owned(),
        Value::from(total_baseline),
    );
    report.insert(
        "total_runner_duration_seconds".to_owned(),
        Value::from(total_baseline),
    );
    report.insert(
        "total_proven_savings_seconds".to_owned(),
        Value::from(total_measured),
    );
    report.insert(
        "total_estimated_savings_seconds".to_owned(),
        Value::from(total_estimated),
    );
    report.insert(
        "total_measured_savings_seconds".to_owned(),
        Value::from(total_measured),
    );
    report.insert(
        "projected_duration_seconds".to_owned(),
        Value::from(std::cmp::max(0, total_baseline - total_estimated)),
    );
    report.insert(
        "savings_percentage".to_owned(),
        Value::from(savings_percentage(total_baseline, total_estimated)),
    );
    report.insert("workflows".to_owned(), Value::Object(workflows));
    report.insert(
        "top_cost_contributors".to_owned(),
        Value::Array(array(data, "top_cost_contributors")),
    );
    report.insert(
        "proven_optimizations".to_owned(),
        Value::Array(proven_optimizations),
    );
    report.insert(
        "retained_checks_matrix".to_owned(),
        Value::Object(object(data, "retained_checks_matrix")),
    );
    Value::Object(report)
}

/// Renders the human-readable report.
///
/// The format is the retired script's, line for line: a CI log greps these
/// labels, so a reworded line is a silent consumer break.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn format_text(report: &Value) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines
        .push("=======================================================================".to_owned());
    lines
        .push("                  CI WORKFLOW COST & SAVINGS REPORT                    ".to_owned());
    lines
        .push("=======================================================================".to_owned());
    lines.push(format!(
        "Disclaimer: {}",
        report
            .get("disclaimer")
            .and_then(Value::as_str)
            .unwrap_or(DISCLAIMER)
    ));
    lines.push(String::new());

    let metadata = report
        .get("sample_metadata")
        .cloned()
        .unwrap_or(Value::Null);
    let workflows: Vec<String> = array(&metadata, "workflows")
        .iter()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect();
    lines.push(format!(
        "Sampled Runs: {} ({} successful, {} failed)",
        seconds(&metadata, "sampled_runs"),
        seconds(&metadata, "successful_runs"),
        seconds(&metadata, "failed_runs")
    ));
    lines.push(format!("Workflows: {}", workflows.join(", ")));
    lines.push(String::new());

    lines.push("--- SUMMARY METRICS ---".to_owned());
    lines.push(format!(
        "Baseline Total Runner Compute: {} runner-seconds",
        seconds(report, "total_runner_duration_seconds")
    ));
    lines.push(format!(
        "Baseline Median Duration Total: {}s",
        seconds(report, "total_baseline_duration_seconds")
    ));
    lines.push(format!(
        "Estimated / Projected Savings: {}s ({}%) (projection)",
        seconds(report, "total_estimated_savings_seconds"),
        report
            .get("savings_percentage")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    ));
    lines.push(format!(
        "Measured Savings: {}s",
        seconds(report, "total_measured_savings_seconds")
    ));
    lines.push(format!(
        "Projected Median Duration Total: {}s",
        seconds(report, "projected_duration_seconds")
    ));
    lines.push(String::new());

    lines.push("--- TOP COST CONTRIBUTORS ---".to_owned());
    for item in array(report, "top_cost_contributors") {
        lines.push(format!(
            "#{} [{}] {}",
            item.get("rank").map_or_else(|| "?".to_owned(), text_of),
            item.get("workflow")
                .map_or_else(|| "all".to_owned(), text_of),
            item.get("category")
                .map_or_else(|| "unknown".to_owned(), text_of)
        ));
        lines.push(format!(
            "   Impact: {}",
            item.get("impact").map_or_else(String::new, text_of)
        ));
    }
    lines.push(String::new());

    lines.push("--- OPTIMIZATIONS & COVERAGE PRESERVATION ---".to_owned());
    for opt in array(report, "proven_optimizations") {
        let kind = opt
            .get("metric_kind")
            .and_then(Value::as_str)
            .unwrap_or(HISTORICAL_ESTIMATE);
        let measured = kind != HISTORICAL_ESTIMATE || opt.get("attributable_runs").is_some();
        if measured {
            let runs = opt.get("attributable_runs").cloned().unwrap_or(Value::Null);
            let savings = opt.get("measured_savings_seconds").map_or_else(
                || seconds(&opt, "estimated_savings_seconds"),
                |_| seconds(&opt, "measured_savings_seconds"),
            );
            lines.push(format!(
                "* {}: -{savings}s [MEASURED: before run {} @ {} vs after run {} @ {}]",
                opt.get("id").map_or_else(|| "opt".to_owned(), text_of),
                labelled(&runs, "before_run_id"),
                labelled(&runs, "before_timestamp"),
                labelled(&runs, "after_run_id"),
                labelled(&runs, "after_timestamp")
            ));
        } else {
            lines.push(format!(
                "* {}: -{}s [HISTORICAL ESTIMATE / PROJECTION]",
                opt.get("id").map_or_else(|| "opt".to_owned(), text_of),
                seconds(&opt, "estimated_savings_seconds")
            ));
        }
        lines.push(format!(
            "  Description: {}",
            opt.get("description").map_or_else(String::new, text_of)
        ));
        lines.push(format!(
            "  Coverage Preserved: {}",
            opt.get("coverage_preserved")
                .map_or_else(String::new, text_of)
        ));
    }
    lines.push(String::new());
    lines.push("--- RETAINED CHECKS MATRIX ---".to_owned());
    for (check, details) in object(report, "retained_checks_matrix") {
        lines.push(format!("* {check}: {}", text_of(&details)));
    }
    lines
        .push("=======================================================================".to_owned());
    lines.join("\n")
}

/// A JSON value as report text: strings bare, everything else rendered.
fn text_of(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// A required-with-fallback field of the attributable-runs block.
fn labelled(runs: &Value, key: &str) -> String {
    runs.get(key).map_or_else(|| "?".to_owned(), text_of)
}

/// The `--check` verdict: a dataset the report cannot be computed from is a
/// failure, and so is a negative saving.
fn check(report: &Value) -> Result<(), HelperError> {
    if seconds(report, "total_baseline_duration_seconds") <= 0 {
        return Err(HelperError::Violation(
            "FAIL: total_baseline_duration_seconds must be > 0".to_owned(),
        ));
    }
    for key in [
        "total_estimated_savings_seconds",
        "total_measured_savings_seconds",
    ] {
        if seconds(report, key) < 0 {
            return Err(HelperError::Violation(format!(
                "FAIL: {key} cannot be negative"
            )));
        }
    }
    println!("OK: ci_workflow_costs check passed.");
    Ok(())
}

/// Runs `do-harness helpers ci-workflow-costs`.
///
/// # Errors
///
/// [`HelperError::Violation`] when the dataset is missing, invalid, or fails
/// `--check`: the sensor verdict, exit 1.
pub fn run(
    root: &Path,
    baseline: Option<&PathBuf>,
    format: Format,
    check_only: bool,
) -> Result<(), HelperError> {
    let path = baseline
        .cloned()
        .unwrap_or_else(|| root.join(DEFAULT_BASELINE));
    let data = load_baseline(&path)
        .map_err(|message| HelperError::Violation(format!("FAIL: ci_workflow_costs: {message}")))?;
    let report = report_for(&data);
    if check_only {
        return check(&report);
    }
    match format {
        Format::Json => println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| report.to_string())
        ),
        Format::Text => println!("{}", format_text(&report)),
    }
    Ok(())
}
