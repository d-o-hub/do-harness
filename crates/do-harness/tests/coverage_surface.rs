//! Integration tests for the coverage sensor's measured surface and
//! executed-test guard (`scripts/check-coverage.sh`).
//!
//! Test-only and vendored report rows execute themselves, so counting them
//! inflates the percentage without describing shipped code; and a run that
//! compiles the targets but executes no tests must not read as a verdict. The
//! fixtures in `support/coverage.rs` are shared with `coverage_sensor.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::doc_markdown)]

mod support;

use std::path::Path;
use std::process::Output;

use support::coverage::{
    LCOV_WITH_BRANCHES, LCOV_WITH_TEST_AND_VENDOR_ROWS, SUMMARY_TWELVE_TESTS_ANSI, path_with,
    scaffold, scaffold_with, script_path,
};

#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

/// Runs the sensor's llvm-cov path against a scaffolded workspace.
fn run_sensor(root: &Path, bin_dir: &Path, extra: &[&str]) -> Output {
    shell::bash()
        .arg(script_path())
        .arg("llvm-cov")
        .arg(root)
        .args(extra)
        .env("PATH", path_with(bin_dir))
        .output()
        .expect("run check-coverage.sh llvm-cov")
}

#[test]
fn default_exclusion_drops_test_and_vendor_rows() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();
    let bin_dir = scaffold(root, LCOV_WITH_TEST_AND_VENDOR_ROWS);

    let output = run_sensor(root, &bin_dir, &[]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the filtered surface is above target, so the run must pass:\n{stdout}"
    );
    assert!(
        stdout.contains(
            "Coverage surface: 1 file(s) measured, 2 of 3 file(s) excluded by the ignore regex, 12 test(s) executed (minimum 1)."
        ),
        "the verdict must state the excluded files and the executed tests, got:\n{stdout}"
    );
    assert!(
        stdout.contains("check-coverage OK: Line coverage is 74.00% (>= 70%)."),
        "the fully covered test and vendor rows must not inflate the percentage:\n{stdout}"
    );
}

#[test]
fn ignore_regex_flag_replaces_the_default_surface() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();
    let bin_dir = scaffold(root, LCOV_WITH_TEST_AND_VENDOR_ROWS);

    let output = run_sensor(root, &bin_dir, &["--ignore-filename-regex", "^$"]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "sensor failed:\n{stdout}");
    assert!(
        stdout.contains("Coverage surface: 3 file(s) measured, 0 of 3 file(s) excluded"),
        "an overriding regex must measure the whole report, got:\n{stdout}"
    );
    assert!(
        stdout.contains("Line coverage is 86.32%"),
        "the override must change the denominator, got:\n{stdout}"
    );
}

#[test]
fn unreadable_test_count_fails_closed() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();
    let bin_dir = scaffold_with(root, LCOV_WITH_BRANCHES, None);

    let output = run_sensor(root, &bin_dir, &[]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !output.status.success(),
        "a run whose executed-test count cannot be read must not pass:\n{stdout}"
    );
    assert!(
        stdout.contains("FAIL: could not read the executed-test count"),
        "the failure must name the missing count and the remedy, got:\n{stdout}"
    );
    assert!(
        stdout.contains("FINDINGS: 1"),
        "expected FINDINGS: 1 for the ratchet, got:\n{stdout}"
    );
}

#[test]
fn ansi_decorated_test_count_is_read() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();
    let bin_dir = scaffold_with(root, LCOV_WITH_BRANCHES, Some(SUMMARY_TWELVE_TESTS_ANSI));

    let output = run_sensor(root, &bin_dir, &[]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "a colour-decorated summary must still yield the count, or the guard is \
         unsatisfiable on every CI run while passing locally:\n{stdout}"
    );
    assert!(
        stdout.contains("12 test(s) executed (minimum 1)."),
        "the styled count must be read as 12, got:\n{stdout}"
    );
    assert!(
        !stdout.contains("could not read the executed-test count"),
        "the failure this guards against must not be reported for a decorated summary:\n{stdout}"
    );

    // The value, not just its presence: a parser that swallowed the digits
    // would pass the read above and compare nothing.
    let compared = run_sensor(root, &bin_dir, &["--min-tests", "13"]);
    let compared_stdout = String::from_utf8_lossy(&compared.stdout);
    assert!(
        !compared.status.success(),
        "a decorated summary of 12 tests is below a minimum of 13:\n{compared_stdout}"
    );
    assert!(
        compared_stdout.contains("12 test(s) executed, below the required minimum of 13"),
        "the decorated count must be the number that is compared, got:\n{compared_stdout}"
    );
}

#[test]
fn below_minimum_test_count_fails_closed() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();
    let bin_dir = scaffold(root, LCOV_WITH_BRANCHES);

    let output = run_sensor(root, &bin_dir, &["--min-tests", "13"]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !output.status.success(),
        "a run below the configured minimum must not pass:\n{stdout}"
    );
    assert!(
        stdout.contains("12 test(s) executed, below the required minimum of 13"),
        "the failure must name the count and the minimum, got:\n{stdout}"
    );
}

#[test]
fn the_self_test_proves_the_rules_hermetically() {
    let output = shell::bash()
        .arg(script_path())
        .arg("--self-test")
        .output()
        .expect("run check-coverage.sh --self-test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the self-test must pass on the shipped script:\n{stdout}"
    );
    assert!(
        stdout.contains("check-coverage self-test OK:"),
        "expected the self-test summary, got:\n{stdout}"
    );
}
