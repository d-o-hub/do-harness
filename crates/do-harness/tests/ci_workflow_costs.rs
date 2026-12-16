//! `do-harness helpers ci-workflow-costs` at the process boundary.
//!
//! The retired Python generator was covered by
//! `scripts/tests/test_ci_workflow_costs.py`; these cases carry that coverage
//! into the shipped binary: the same totals and the same report labels, plus
//! the fail-closed verdicts a sensor needs (`--check` refuses a dataset it
//! cannot compute from, and a negative saving is not a report).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn harness() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_do-harness"))
}

fn run(root: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(harness())
        .arg("--root")
        .arg(root)
        .args(args)
        .current_dir(root)
        .output()
        .expect("run the harness");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn fixture(body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("baseline.json");
    std::fs::write(&path, body).unwrap();
    (dir, path)
}

const SAMPLE: &str = r#"{
  "schema_version": 1,
  "sample_metadata": {
    "sampled_runs": 10,
    "successful_runs": 8,
    "failed_runs": 2,
    "workflows": ["verify.yml", "scheduled.yml"]
  },
  "baseline_metrics": {
    "verify.yml": {
      "jobs": {
        "verify": {
          "runner": "ubuntu-latest",
          "median_duration_seconds": 200,
          "steps": {"checkout": {"duration_seconds": 5}, "build": {"duration_seconds": 195}}
        },
        "dsh_bundle": {
          "runner": "ubuntu-latest",
          "median_duration_seconds": 150,
          "steps": {"build": {"duration_seconds": 150}}
        }
      }
    },
    "scheduled.yml": {
      "jobs": {
        "scheduled": {"runner": "ubuntu-24.04", "median_duration_seconds": 500, "steps": {"verify": {"duration_seconds": 500}}}
      }
    }
  },
  "top_cost_contributors": [
    {"rank": 1, "category": "Scheduled Coverage", "workflow": "scheduled.yml", "impact": "High duration"}
  ],
  "proven_optimizations": [
    {
      "id": "consolidate_dsh_bundle",
      "description": "Consolidate dsh_bundle into verify job.",
      "estimated_savings_seconds": 150,
      "metric_kind": "historical_estimate",
      "coverage_preserved": "Runs node tests on release binary."
    }
  ],
  "retained_checks_matrix": {"MSRV": "Check and test on Rust 1.85"}
}"#;

const MEASURED: &str = r#"{
  "schema_version": 2,
  "sample_metadata": {"attributable_sample": true},
  "baseline_metrics": {
    "verify.yml": {"jobs": {"verify": {"median_duration_seconds": 100, "steps": {}}}}
  },
  "top_cost_contributors": [],
  "proven_optimizations": [
    {
      "id": "real_step_cache",
      "description": "Cache step",
      "measured_savings_seconds": 25,
      "metric_kind": "measured_runner_seconds",
      "attributable_runs": {
        "before_run_id": "111000",
        "before_timestamp": "2026-10-14T10:00:00Z",
        "after_run_id": "111001",
        "after_timestamp": "2026-10-14T11:00:00Z"
      },
      "coverage_preserved": "Identical step output."
    }
  ],
  "retained_checks_matrix": {}
}"#;

/// The repository's own dataset is a valid baseline: the sensor's verdict.
#[test]
fn the_repository_baseline_passes_check() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (code, stdout, stderr) = run(&root, &["helpers", "ci-workflow-costs", "--check"]);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    assert!(stdout.contains("OK: ci_workflow_costs check passed."));
}

/// The text report keeps the labels and totals CI logs are grepped for.
#[test]
fn the_text_report_reports_the_baseline_totals() {
    let (dir, baseline) = fixture(SAMPLE);
    let (code, stdout, stderr) = run(
        dir.path(),
        &[
            "helpers",
            "ci-workflow-costs",
            "--baseline",
            baseline.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(0), "stderr: {stderr}");
    for expected in [
        "CI WORKFLOW COST & SAVINGS REPORT",
        "Baseline Total Runner Compute: 850 runner-seconds",
        "Baseline Median Duration Total: 850s",
        "Estimated / Projected Savings: 150s (17.6%) (projection)",
        "Measured Savings: 0s",
        "Projected Median Duration Total: 700s",
        "#1 [scheduled.yml] Scheduled Coverage",
        "consolidate_dsh_bundle: -150s [HISTORICAL ESTIMATE / PROJECTION]",
        "MSRV: Check and test on Rust 1.85",
    ] {
        assert!(
            stdout.contains(expected),
            "missing {expected:?} in:\n{stdout}"
        );
    }
    assert!(!stdout.contains("Proven Savings From Optimization"));
}

/// A declared measurement is the only thing counted as measured savings, and
/// the report names the runs it is attributed to.
#[test]
fn measured_savings_are_reported_with_their_attributable_runs() {
    let (dir, baseline) = fixture(MEASURED);
    let (code, stdout, stderr) = run(
        dir.path(),
        &[
            "helpers",
            "ci-workflow-costs",
            "--baseline",
            baseline.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(0), "stderr: {stderr}");
    assert!(stdout.contains("Measured Savings: 25s"));
    assert!(stdout.contains("before run 111000"));
    assert!(stdout.contains("after run 111001"));
    assert!(stdout.contains("[MEASURED:"));
}

/// `--format json` carries the same arithmetic for a caller that parses.
#[test]
fn the_json_report_carries_the_same_totals() {
    let (dir, baseline) = fixture(SAMPLE);
    let (code, stdout, stderr) = run(
        dir.path(),
        &[
            "helpers",
            "ci-workflow-costs",
            "--baseline",
            baseline.to_str().unwrap(),
            "--format",
            "json",
        ],
    );
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["total_baseline_duration_seconds"], 850);
    assert_eq!(report["total_runner_duration_seconds"], 850);
    assert_eq!(report["total_estimated_savings_seconds"], 150);
    assert_eq!(report["total_measured_savings_seconds"], 0);
    assert_eq!(report["projected_duration_seconds"], 700);
    assert_eq!(report["savings_percentage"], 17.6);
    assert_eq!(
        report["workflows"]["verify.yml"]["total_median_duration_seconds"],
        350
    );
    assert_eq!(
        report["workflows"]["verify.yml"]["jobs"]["verify"]["steps_count"],
        2
    );
    assert_eq!(
        report["workflows"]["scheduled.yml"]["jobs"]["scheduled"]["runner"],
        "ubuntu-24.04"
    );
}

/// A dataset that is not there fails closed and names the input.
#[test]
fn a_missing_dataset_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("absent.json");
    let (code, _stdout, stderr) = run(
        dir.path(),
        &[
            "helpers",
            "ci-workflow-costs",
            "--baseline",
            missing.to_str().unwrap(),
            "--check",
        ],
    );
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains("FAIL: ci_workflow_costs: Baseline dataset file not found"),
        "stderr: {stderr}"
    );
}

/// A dataset without the two tables the report is built from is refused, not
/// reported as zero.
#[test]
fn an_incomplete_dataset_fails_closed() {
    let (dir, baseline) = fixture(r#"{"incomplete": true}"#);
    let (code, _stdout, stderr) = run(
        dir.path(),
        &[
            "helpers",
            "ci-workflow-costs",
            "--baseline",
            baseline.to_str().unwrap(),
            "--check",
        ],
    );
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains("Invalid baseline schema in"),
        "stderr: {stderr}"
    );
}

/// A report over an empty baseline is not evidence, so `--check` refuses it.
#[test]
fn a_zero_baseline_is_refused() {
    let (dir, baseline) = fixture(r#"{"baseline_metrics": {}, "top_cost_contributors": []}"#);
    let (code, _stdout, stderr) = run(
        dir.path(),
        &[
            "helpers",
            "ci-workflow-costs",
            "--baseline",
            baseline.to_str().unwrap(),
            "--check",
        ],
    );
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains("FAIL: total_baseline_duration_seconds must be > 0"),
        "stderr: {stderr}"
    );
}

/// A negative saving is a broken baseline, not a large improvement.
#[test]
fn a_negative_saving_is_refused() {
    let body = r#"{
      "baseline_metrics": {"verify.yml": {"jobs": {"verify": {"median_duration_seconds": 10, "steps": {}}}}},
      "top_cost_contributors": [],
      "proven_optimizations": [
        {"id": "regression", "estimated_savings_seconds": -5, "metric_kind": "historical_estimate"}
      ]
    }"#;
    let (dir, baseline) = fixture(body);
    let (code, _stdout, stderr) = run(
        dir.path(),
        &[
            "helpers",
            "ci-workflow-costs",
            "--baseline",
            baseline.to_str().unwrap(),
            "--check",
        ],
    );
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains("FAIL: total_estimated_savings_seconds cannot be negative"),
        "stderr: {stderr}"
    );
}
