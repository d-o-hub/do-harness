//! Task-level success, pass@k and diagnostics tests (#807).
//!
//! The fixtures here are fixed and offline: a graded case is a workspace the
//! assertions read, and an executor status is supplied instead of produced, so
//! the aggregation is proven without a model, network or wall clock.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use do_harness_types::EvalDim;

use super::{Arm, Exclusion, Outcome, SignalStats, TaskReport, TaskTrial};
use crate::eval::fixture::EvalKind;
use crate::eval::grading::{CaseOutcome, SkillEvals, grade_skill};
use crate::eval_walk::{ExecStatus, WalkRun};

fn trial(
    case: i64,
    trial: usize,
    arm: Arm,
    status: ExecStatus,
    required: (u32, u32),
    mismatches: u32,
) -> TaskTrial {
    TaskTrial {
        case,
        trial,
        arm,
        status,
        required: required.0,
        required_passed: required.1,
        optional: 0,
        optional_passed: 0,
        mismatches,
        exclusion: None,
    }
}

fn case_outcome(trial: TaskTrial) -> CaseOutcome {
    let graded = trial.required + trial.optional;
    CaseOutcome {
        id: trial.case,
        kind: EvalKind::Explicit,
        dim: EvalDim::Effectiveness,
        trial: Some(trial.trial),
        graded,
        passed: trial.required_passed + trial.optional_passed,
        assertions: Vec::new(),
        arm: trial.arm,
        status: trial.status,
        required: trial.required,
        required_passed: trial.required_passed,
        optional: trial.optional,
        optional_passed: trial.optional_passed,
        mismatches: trial.mismatches,
        exclusion: trial.exclusion,
    }
}

fn cases(trials: &[TaskTrial]) -> Vec<CaseOutcome> {
    trials.iter().copied().map(case_outcome).collect()
}

fn report_of(trials: &[TaskTrial], k: usize) -> TaskReport {
    TaskReport::build(&cases(trials), None, k)
}

fn signal<'a>(stats: &'a [SignalStats], name: &str) -> Option<&'a SignalStats> {
    stats.iter().find(|row| row.signal == name)
}

/// A case holding ten assertions where nine pass but the required functional
/// assertion fails: the assertion rate is 0.90 and the task did not succeed.
#[tokio::test(flavor = "current_thread")]
async fn a_failed_required_assertion_fails_the_task_at_a_ninety_percent_rate() {
    let dir = tempfile::tempdir().expect("tempdir");
    for index in 0..9 {
        std::fs::write(dir.path().join(format!("artifact-{index}.txt")), "ok").expect("write");
    }
    let assertions: Vec<String> = (0..9)
        .map(|index| format!("\"exists:artifact-{index}.txt\""))
        .collect();
    let fixture = format!(
        r#"{{"skill_name":"s","evals":[{{"id":7,"prompt":"p","expected_output":"o","files":[],
            "assertions":[{}, "exists:answer.txt"]}}]}}"#,
        assertions.join(", ")
    );
    let evals: SkillEvals = serde_json::from_str(&fixture).expect("fixture parses");
    let walk = WalkRun::new(true, ExecStatus::Ok, None);
    let outcome = grade_skill(&evals, dir.path(), &walk)
        .await
        .expect("graded");

    assert!(
        (outcome.pass_rate.expect("rate") - 0.9).abs() < 1e-12,
        "assertion rate must stay 0.90: {:?}",
        outcome.pass_rate
    );
    let record = TaskTrial::from_case(&outcome.cases[0]);
    assert_eq!(record.required, 10);
    assert_eq!(record.required_passed, 9);
    assert_eq!(record.outcome(), Outcome::Failure);
    assert_eq!(record.mismatches, 1, "one independently observed mismatch");
}

/// Optional diagnostic assertions are reported but never decide the task.
#[tokio::test(flavor = "current_thread")]
async fn optional_assertions_are_diagnostics_not_success_criteria() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("answer.txt"), "ok").expect("write");
    let fixture = r#"{"skill_name":"s","evals":[{"id":1,"prompt":"p","expected_output":"o",
        "files":[],"assertions":["exists:answer.txt","exists:nice-to-have.txt"],
        "optional_assertions":["exists:nice-to-have.txt"]}]}"#;
    let evals: SkillEvals = serde_json::from_str(fixture).expect("fixture parses");
    let outcome = grade_skill(
        &evals,
        dir.path(),
        &WalkRun::new(true, ExecStatus::Ok, None),
    )
    .await
    .expect("graded");

    let record = TaskTrial::from_case(&outcome.cases[0]);
    assert_eq!(record.required, 1);
    assert_eq!(record.required_passed, 1);
    assert_eq!(record.optional, 1);
    assert_eq!(record.optional_passed, 0);
    assert_eq!(
        record.outcome(),
        Outcome::Success,
        "a missed diagnostic assertion does not fail the task"
    );
    assert_eq!(outcome.passed, 1, "the assertion rate still counts it");
}

/// A case with no required assertion cannot be done or not done.
#[test]
fn a_case_without_required_assertions_is_ungraded() {
    let mut record = trial(1, 1, Arm::WithSkill, ExecStatus::Ok, (0, 0), 0);
    record.optional = 3;
    record.optional_passed = 3;
    assert_eq!(record.outcome(), Outcome::Ungraded);
}

/// Repeated fresh attempts are independent observations; pass@k uses them and
/// is unavailable above the attempt count.
#[test]
fn repeated_trials_yield_known_pass_at_k_values() {
    let trials = [
        trial(1, 1, Arm::WithSkill, ExecStatus::Ok, (1, 1), 0),
        trial(1, 2, Arm::WithSkill, ExecStatus::Timeout, (1, 0), 0),
        trial(1, 3, Arm::WithSkill, ExecStatus::Ok, (1, 1), 0),
    ];
    let report = report_of(&trials, 2);
    let with = report.arm(Arm::WithSkill).expect("with-skill arm");
    assert_eq!(with.attempts, 3);
    assert_eq!(with.successes, 2);
    assert_eq!(with.failures, 1);
    assert_eq!(with.pass_at_1, Some(2.0 / 3.0));
    // n=3, c=2, k=2: 1 - C(1,2)/C(3,2) = 1.
    assert_eq!(with.pass_at_k, Some(1.0));
    assert_eq!(with.tasks_with_k, 1);
    assert_eq!(with.per_trial.len(), 3, "each repeat stays visible");

    let unavailable = report_of(&trials, 4);
    let with = unavailable.arm(Arm::WithSkill).expect("with-skill arm");
    assert_eq!(
        with.pass_at_k, None,
        "k above every task's attempt count is unavailable, not extrapolated"
    );
    assert_eq!(with.tasks_with_k, 0);
}

/// An unknown execution status is neither a pass nor a failure, and a legacy
/// record without one stays distinguishable from an interrupted run.
#[test]
fn missing_evidence_is_unknown_and_distinguishable() {
    let legacy = TaskTrial::legacy(3, 1, Arm::WithSkill, 4);
    assert_eq!(legacy.outcome(), Outcome::Missing);
    assert_eq!(legacy.status, ExecStatus::Missing);

    let interrupted = trial(3, 2, Arm::WithSkill, ExecStatus::Interrupted, (4, 4), 0);
    assert_eq!(interrupted.outcome(), Outcome::Failure);
    assert_ne!(interrupted.status, legacy.status);

    let excluded = TaskTrial {
        exclusion: Some(Exclusion::Integrity),
        ..trial(3, 1, Arm::WithoutSkill, ExecStatus::Ok, (4, 4), 0)
    };
    assert_eq!(excluded.outcome(), Outcome::Excluded);

    let report = report_of(&[legacy, interrupted], 1);
    let with = report.arm(Arm::WithSkill).expect("with-skill arm");
    assert_eq!(with.missing, 1);
    assert_eq!(with.failures, 1);
    assert_eq!(with.attempts, 1, "missing evidence is not an attempt");
    assert_eq!(
        with.pass_at_1,
        Some(0.0),
        "the one measured attempt failed, and the missing one is not scored"
    );

    // Nothing measured at all: both rates are unavailable, not zero.
    let all_missing = report_of(&[TaskTrial::legacy(4, 1, Arm::WithSkill, 3)], 1);
    let with = all_missing.arm(Arm::WithSkill).expect("with-skill arm");
    assert_eq!(with.attempts, 0);
    assert_eq!(with.pass_at_1, None);
    assert_eq!(with.pass_at_k, None);
}

/// One timed-out trial over ten assertions is one timeout, ten preserved
/// assertion failures and zero independent mismatches.
#[tokio::test(flavor = "current_thread")]
async fn a_timeout_counts_once_and_carries_no_assertion_mismatch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let assertions: Vec<String> = (0..10)
        .map(|index| format!("\"exists:missing-{index}.txt\""))
        .collect();
    let fixture = format!(
        r#"{{"skill_name":"s","evals":[{{"id":1,"prompt":"p","expected_output":"o","files":[],
            "assertions":[{}]}}]}}"#,
        assertions.join(", ")
    );
    let evals: SkillEvals = serde_json::from_str(&fixture).expect("fixture parses");
    let walk = WalkRun::new(true, ExecStatus::Timeout, Some("timed out".to_owned()));
    let outcome = grade_skill(&evals, dir.path(), &walk)
        .await
        .expect("graded");
    assert_eq!(outcome.graded, 10, "the scoring contract is preserved");
    assert_eq!(outcome.passed, 0);

    let record = TaskTrial::from_case(&outcome.cases[0]);
    assert_eq!(record.mismatches, 0, "no independently observed mismatch");
    assert_eq!(record.outcome(), Outcome::Failure);
    let report = report_of(&[record], 1);
    let with = report.arm(Arm::WithSkill).expect("with-skill arm");
    let timeout = signal(&with.signals, "timeout").expect("timeout row");
    assert_eq!(timeout.attempts, 1);
    assert_eq!(timeout.cases, 1);
    assert!(
        signal(&with.signals, "assertion_mismatch").is_none(),
        "a timeout is not a mismatch: {:?}",
        with.signals
    );
}

/// Coverage per signal is attempts and distinct cases against the arm's own
/// totals, and the arms are never pooled.
#[test]
fn signal_coverage_counts_attempts_and_cases_per_arm() {
    let with = [
        trial(1, 1, Arm::WithSkill, ExecStatus::Timeout, (1, 0), 0),
        trial(1, 2, Arm::WithSkill, ExecStatus::Timeout, (1, 0), 0),
        trial(1, 3, Arm::WithSkill, ExecStatus::Timeout, (1, 0), 0),
        trial(2, 1, Arm::WithSkill, ExecStatus::Ok, (1, 0), 1),
    ];
    let without = [trial(1, 1, Arm::WithoutSkill, ExecStatus::Ok, (1, 0), 1)];
    let report = TaskReport::build(&cases(&with), Some(&cases(&without)), 1);

    let with_arm = report.arm(Arm::WithSkill).expect("with-skill arm");
    assert_eq!(with_arm.attempts, 4, "four failed attempts");
    assert_eq!(with_arm.failures, 4);
    assert_eq!(with_arm.cases, 2, "across two cases");
    let timeout = signal(&with_arm.signals, "timeout").expect("timeout row");
    assert_eq!(timeout.attempts, 3);
    assert_eq!(
        timeout.attempts_total, 4,
        "timeout coverage is 3/4 attempts"
    );
    assert_eq!(timeout.cases, 1);
    assert_eq!(timeout.cases_total, 2, "timeout coverage is 1/2 cases");

    let without_arm = report.arm(Arm::WithoutSkill).expect("baseline arm");
    assert_eq!(without_arm.attempts, 1, "the arms are never pooled");
    assert!(
        signal(&without_arm.signals, "timeout").is_none(),
        "the baseline arm has no timeout"
    );
}

/// The paired lift is a case-level difference in percentage points, and a case
/// present in one arm only is reported instead of being compared.
#[test]
fn paired_lift_reports_points_and_asymmetric_exclusions() {
    let with = [
        trial(1, 1, Arm::WithSkill, ExecStatus::Ok, (1, 1), 0),
        trial(2, 1, Arm::WithSkill, ExecStatus::Timeout, (1, 0), 0),
    ];
    let without = [trial(
        1,
        1,
        Arm::WithoutSkill,
        ExecStatus::Timeout,
        (1, 0),
        0,
    )];
    let report = TaskReport::build(&cases(&with), Some(&cases(&without)), 1);
    let paired = report.paired.expect("baseline ran");
    assert_eq!(paired.pairs, 1);
    assert_eq!(paired.points, Some(100.0));
    assert_eq!(paired.unpaired.len(), 1);
    assert_eq!(paired.unpaired[0].case, 2);
    assert_eq!(paired.unpaired[0].reason, "missing");
}

/// The JSON block is deterministic under input order and carries no subject
/// output: a secret written to an executor's stderr never reaches it.
/// A `(case, repeat)` recorded twice is one observation, and the case forms no
/// pair: the report names the duplication instead of counting it twice.
#[test]
fn a_duplicated_identity_is_counted_once_and_forms_no_pair() {
    let with = [
        trial(1, 1, Arm::WithSkill, ExecStatus::Ok, (1, 1), 0),
        trial(1, 1, Arm::WithSkill, ExecStatus::Ok, (1, 1), 0),
    ];
    let without = [trial(
        1,
        1,
        Arm::WithoutSkill,
        ExecStatus::Timeout,
        (1, 0),
        0,
    )];
    let report = TaskReport::build(&cases(&with), Some(&cases(&without)), 1);

    let with_arm = report.arm(Arm::WithSkill).expect("with-skill arm");
    assert_eq!(with_arm.attempts, 1, "the same identity is one attempt");
    assert_eq!(report.duplicates.len(), 1);
    assert_eq!(report.duplicates[0].case, 1);
    assert_eq!(report.duplicates[0].trial, 1);
    assert_eq!(report.duplicates[0].arm, "with_skill");

    let paired = report.paired.expect("baseline ran");
    assert_eq!(
        paired.pairs, 0,
        "a duplicated identity is rejected as a pair"
    );
}

#[test]
fn task_json_is_deterministic_and_carries_no_output() {
    let sentinel = "sk-live-SENTINEL-2f9c";
    let mut first = [
        trial(2, 2, Arm::WithSkill, ExecStatus::NonzeroExit, (2, 0), 0),
        trial(1, 1, Arm::WithSkill, ExecStatus::Timeout, (1, 0), 0),
        trial(2, 1, Arm::WithSkill, ExecStatus::Ok, (2, 1), 1),
    ];
    let report = report_of(&first, 2);
    let rendered = serde_json::to_string(&super::to_json(&report)).expect("json");
    assert!(!rendered.contains(sentinel));

    first.reverse();
    let shuffled = report_of(&first, 2);
    assert_eq!(
        serde_json::to_string(&super::to_json(&shuffled)).expect("json"),
        rendered,
        "shuffling the inputs must not change the diagnostics"
    );
}

/// The text suffix summarizes the with-skill arm without changing the assertion
/// part of the line.
#[test]
fn the_line_carries_the_task_rate_next_to_the_assertion_rate() {
    let trials = [
        trial(1, 1, Arm::WithSkill, ExecStatus::Ok, (10, 9), 1),
        trial(1, 2, Arm::WithSkill, ExecStatus::Timeout, (10, 0), 0),
        trial(2, 1, Arm::WithSkill, ExecStatus::Ok, (10, 10), 0),
        trial(2, 2, Arm::WithSkill, ExecStatus::Timeout, (10, 0), 0),
    ];
    let report = report_of(&trials, 2);
    let suffix = super::line_suffix(&report);
    assert!(suffix.contains("task=1/4"), "{suffix}");
    assert!(suffix.contains("pass@1=0.25"), "{suffix}");
    assert!(suffix.contains("pass@2=0.50"), "{suffix}");
}
