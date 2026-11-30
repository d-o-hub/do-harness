//! Reading a runner's declared `COVERAGE:` report.
//!
//! Kept apart from the mapping policy: this half answers "what did the runner
//! actually execute", and every ambiguous shape lands on `unknown` rather than
//! on a verdict.

use std::collections::BTreeSet;

use serde::Deserialize;

use super::{
    Branch, MAX_REPORT_ROWS, ScenarioOutcome, TestOutcome, TestResult, TestResults, VERSION,
    valid_id,
};

/// One sensor's declared coverage report, classified rather than guessed.
pub(super) enum Report {
    /// A versioned report with at most [`MAX_REPORT_ROWS`] unique, valid rows.
    Valid(Vec<TestResult>),
    /// A marker was present but is unusable: wrong schema, oversized, duplicate
    /// or malformed. Never treated as evidence of absence or presence.
    Unusable,
    /// No usable marker at all.
    Absent,
}

pub(super) fn parse_report(coverage: &serde_json::Value) -> Report {
    // A `null` marker means "a COVERAGE line was present but unparsable" (see
    // `evidence::coverage_from_output`): unusable, not absent.
    if coverage.is_null() {
        return Report::Unusable;
    }
    let Ok(results) = TestResults::deserialize(coverage) else {
        return Report::Unusable;
    };
    if results.scenario_schema_version != VERSION || results.tests.len() > MAX_REPORT_ROWS {
        return Report::Unusable;
    }
    let mut ids = BTreeSet::new();
    if !results
        .tests
        .iter()
        .all(|test| valid_id(&test.id) && ids.insert(&test.id))
    {
        return Report::Unusable;
    }
    Report::Valid(results.tests)
}

pub(super) fn outcome(
    test_id: &str,
    expected: Branch,
    report: Option<&Report>,
    sensor_passed: bool,
) -> ScenarioOutcome {
    match report {
        Some(Report::Valid(tests)) => {
            let mut matches = tests.iter().filter(|test| test.id == test_id);
            let Some(test) = matches.next() else {
                return ScenarioOutcome::NotRun;
            };
            match test.outcome {
                // Execution proof requires the sensor that ran this test to have
                // passed, the reported branch to be the expected one, and the
                // row not to be a skip: a skipped or zero-test run executes
                // nothing.
                TestOutcome::Passed if sensor_passed && test.branch == expected => {
                    ScenarioOutcome::Passed
                }
                TestOutcome::Passed | TestOutcome::Failed => ScenarioOutcome::Failed,
                TestOutcome::Skipped => ScenarioOutcome::Skipped,
            }
        }
        // No report, or one that cannot be read, is `unknown`: never `not_run`
        // (which claims the runner omitted the test) and never a pass won by an
        // earlier valid marker.
        Some(Report::Unusable | Report::Absent) | None => ScenarioOutcome::Unknown,
    }
}
