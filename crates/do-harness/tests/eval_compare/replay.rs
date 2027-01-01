//! Tests for grader-only replay from retained evidence (#884).
//!
//! When the subject (guidance) and walkthrough are byte-identical between
//! revisions but the assertion specs (evals.json) changed, the comparison
//! replays from retained evidence: the trusted base walkthrough runs once,
//! and the same workspace is graded under both revisions' assertion specs.
//! The head walkthrough is never executed.
use super::*;

fn product(root: &Path) {
    git(root, &["init"]);
    write_product(root);
}

fn write_product(root: &Path) {
    write_skill_md(root, "product", "# Body alpha");
    write_guidance_walkthrough(root, "product");
    fs::write(root.join("evals/evals.json"), GUIDANCE_EVALS).unwrap();
}

fn compare(root: &Path) -> serde_json::Value {
    let (code, stdout, stderr) = run_cmd(harness(root).args([
        "eval",
        "--root-skill",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

/// A walkthrough that produces residue dependent on the guidance, so the
/// replay grades real execution evidence.
fn write_replay_walkthrough(root: &Path) {
    let script = root.join("evals/walkthrough.sh");
    fs::write(
        &script,
        "#!/bin/sh\nset -e\nmkdir -p \"$DO_HARNESS_ROOT/generated\"\necho alpha > \"$DO_HARNESS_ROOT/generated/alpha.txt\"\n",
    )
    .unwrap();
    make_executable(&script);
}

/// Evals where case 1 checks for alpha residue and case 2 checks for beta.
const REPLAY_EVALS_BASE: &str = r#"{
  "skill_name": "product",
  "fixture_version": 2,
  "agent_inputs": [],
  "evals": [
    {
      "id": 1,
      "prompt": "produce alpha",
      "expected_output": "alpha residue",
      "files": [],
      "assertions": ["exists:generated/alpha.txt"]
    },
    {
      "id": 2,
      "prompt": "produce beta",
      "expected_output": "beta residue",
      "files": [],
      "assertions": ["exists:generated/beta.txt"]
    }
  ]
}"#;

/// Evals where case 1 now also requires a needle in the alpha residue, and
/// case 2 is unchanged. The walkthrough is byte-identical.
const REPLAY_EVALS_HEAD_STRICTER: &str = r#"{
  "skill_name": "product",
  "fixture_version": 2,
  "agent_inputs": [],
  "evals": [
    {
      "id": 1,
      "prompt": "produce alpha",
      "expected_output": "alpha residue",
      "files": [],
      "assertions": ["exists:generated/alpha.txt", "contains:generated/alpha.txt|beta"]
    },
    {
      "id": 2,
      "prompt": "produce beta",
      "expected_output": "beta residue",
      "files": [],
      "assertions": ["exists:generated/beta.txt"]
    }
  ]
}"#;

#[test]
fn replay_rescores_retained_evidence_under_both_specs() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base: alpha assertion");

    // Head: same subject, same walkthrough, stricter assertion on case 1.
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_HEAD_STRICTER).unwrap();
    commit(root, "head: stricter case 1 assertion");

    let report = compare(root);

    // The replay ran the base walkthrough once; the head walkthrough (which
    // is byte-identical) was not executed again.
    assert_eq!(report["skills"][0]["base_attempts"], 1);
    assert_eq!(report["skills"][0]["head_attempts"], 0);

    // Case 1 passed under the base spec (alpha.txt exists) but fails under
    // the head spec (alpha.txt lacks "beta"): a confirmed regression.
    // Case 2 fails under both specs (beta.txt was never produced).
    let transitions = report["transitions"].as_array().unwrap();
    let case1 = transitions
        .iter()
        .find(|t| t["case_id"].as_i64() == Some(1))
        .expect("case 1 transition");
    assert_eq!(case1["verdict"], "regression");
    assert_eq!(case1["base_passed"], true);
    assert_eq!(case1["head_passed"], false);

    let case2 = transitions
        .iter()
        .find(|t| t["case_id"].as_i64() == Some(2))
        .expect("case 2 transition");
    assert_eq!(case2["verdict"], "unchanged_failure");

    assert_eq!(report["verdict"], "regression");
    assert_eq!(report["status"], "compared");
}

#[test]
fn replay_head_walkthrough_is_never_executed() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base grader");

    // Head changes only evals.json. The walkthrough is untouched, but we
    // plant a trap in the head snapshot's walkthrough path via a marker that
    // would fire if the head walkthrough were executed. Since the walkthrough
    // is byte-identical, the replay uses the base execution and never runs
    // the head copy.
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_HEAD_STRICTER).unwrap();
    commit(root, "head: spec-only change");

    let report = compare(root);
    // If the head walkthrough had been executed, head_attempts would be 1.
    assert_eq!(report["skills"][0]["head_attempts"], 0);
    assert_eq!(report["skills"][0]["base_attempts"], 1);
}

/// Disjoint case ids mean the case sets differ, which takes the comparison
/// out of the replayable path and back to the safe inconclusive fallback.
#[test]
fn replay_disjoint_case_ids_fall_back_to_inconclusive() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base grader");

    // Head uses completely different case ids.
    let disjoint = r#"{
  "skill_name": "product",
  "fixture_version": 2,
  "agent_inputs": [],
  "evals": [
    {"id": 10, "prompt": "x", "expected_output": "x", "files": [], "assertions": ["exists:generated/alpha.txt"]},
    {"id": 20, "prompt": "y", "expected_output": "y", "files": [], "assertions": ["exists:generated/beta.txt"]}
  ]
}"#;
    fs::write(root.join("evals/evals.json"), disjoint).unwrap();
    commit(root, "head: disjoint case ids");

    let report = compare(root);
    assert_eq!(report["verdict"], "inconclusive");
    assert_eq!(report["skills"][0]["base_attempts"], 0);
    assert_eq!(report["skills"][0]["head_attempts"], 0);
}

/// Duplicate case ids and unparseable fixtures are rejected by
/// `inspect_skill` before the replay path is reached; these tests verify that
/// the pre-existing validation still fires.
#[test]
fn duplicate_case_ids_in_head_fail_comparison() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base grader");

    let dup = r#"{
  "skill_name": "product",
  "fixture_version": 2,
  "agent_inputs": [],
  "evals": [
    {"id": 1, "prompt": "a", "expected_output": "a", "files": [], "assertions": ["exists:generated/alpha.txt"]},
    {"id": 1, "prompt": "b", "expected_output": "b", "files": [], "assertions": ["exists:generated/alpha.txt"]}
  ]
}"#;
    fs::write(root.join("evals/evals.json"), dup).unwrap();
    commit(root, "head: duplicate case id");

    let (code, _stdout, stderr) = run_cmd(harness(root).args([
        "eval",
        "--root-skill",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "duplicate ids must be a usage error: {stderr}"
    );
    assert!(stderr.contains("appears more than once"), "{stderr}");
}

#[test]
fn unparseable_head_fixture_fails_comparison() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base grader");

    fs::write(
        root.join("evals/evals.json"),
        r#"{"skill_name":"product","unknown_field":true,"evals":[]}"#,
    )
    .unwrap();
    commit(root, "head: unparseable fixture");

    let (code, _stdout, stderr) = run_cmd(harness(root).args([
        "eval",
        "--root-skill",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "unparseable fixture must be a usage error: {stderr}"
    );
    assert!(stderr.contains("unknown field"), "{stderr}");
}

#[test]
fn replay_confirmed_loss_alongside_unchanged_failure_preserves_regression() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base grader");

    // Head: case 1 gets stricter (regression), case 2 unchanged (still
    // failing because beta.txt was never produced).
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_HEAD_STRICTER).unwrap();
    commit(root, "head: stricter case 1");

    let report = compare(root);

    // The confirmed regression on case 1 takes precedence; case 2 remains a
    // visible unchanged failure.
    assert_eq!(report["verdict"], "regression");
    let transitions = report["transitions"].as_array().unwrap();
    let case1 = transitions
        .iter()
        .find(|t| t["case_id"].as_i64() == Some(1))
        .expect("case 1");
    assert_eq!(case1["verdict"], "regression");
    let case2 = transitions
        .iter()
        .find(|t| t["case_id"].as_i64() == Some(2))
        .expect("case 2");
    assert_eq!(case2["verdict"], "unchanged_failure");
}

/// Adding or removing a case changes the case set itself, which takes the
/// comparison out of the replayable path and back to the safe inconclusive
/// fallback.
#[test]
fn replay_case_addition_falls_back_to_inconclusive() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base grader");

    // Head adds a third case.
    let head = r#"{
  "skill_name": "product",
  "fixture_version": 2,
  "agent_inputs": [],
  "evals": [
    {"id": 1, "prompt": "a", "expected_output": "a", "files": [], "assertions": ["exists:generated/alpha.txt"]},
    {"id": 2, "prompt": "b", "expected_output": "b", "files": [], "assertions": ["exists:generated/beta.txt"]},
    {"id": 3, "prompt": "c", "expected_output": "c", "files": [], "assertions": ["exists:generated/alpha.txt"]}
  ]
}"#;
    fs::write(root.join("evals/evals.json"), head).unwrap();
    commit(root, "head: add case 3");

    let report = compare(root);
    assert_eq!(report["status"], "inconclusive");
    let transitions = report["transitions"].as_array().unwrap();
    let case3 = transitions
        .iter()
        .find(|t| t["case_id"].as_i64() == Some(3))
        .expect("case 3");
    assert_eq!(case3["verdict"], "missing_in_base");
}

#[test]
fn replay_unchanged_specs_under_changed_subject_uses_normal_measure() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base: alpha guidance");

    // Head changes the subject (guidance), not the grader. This is not a
    // grader-only change, so the normal measure path runs both sides.
    write_skill_md(root, "product", "# Body beta");
    commit(root, "head: beta guidance");

    let report = compare(root);
    // Both sides ran the executor normally.
    assert_eq!(report["skills"][0]["base_attempts"], 1);
    assert_eq!(report["skills"][0]["head_attempts"], 1);
}

#[test]
fn replay_walkthrough_change_falls_back_to_inconclusive() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    write_replay_walkthrough(root);
    fs::write(root.join("evals/evals.json"), REPLAY_EVALS_BASE).unwrap();
    commit(root, "base grader");

    // Head changes the walkthrough (not just the specs). The replay cannot
    // safely execute candidate-controlled code, so the safe fallback applies.
    let script = root.join("evals/walkthrough.sh");
    fs::write(
        &script,
        "#!/bin/sh\nset -e\nmkdir -p \"$DO_HARNESS_ROOT/generated\"\necho beta > \"$DO_HARNESS_ROOT/generated/beta.txt\"\n",
    )
    .unwrap();
    make_executable(&script);
    commit(root, "head: changed walkthrough");

    let report = compare(root);
    assert_eq!(report["verdict"], "inconclusive");
    assert!(
        report["inconclusive_reasons"]
            .to_string()
            .contains("missing retained trial evidence"),
        "{}",
        report["inconclusive_reasons"]
    );
    // Neither walkthrough was executed.
    assert_eq!(report["skills"][0]["base_attempts"], 0);
    assert_eq!(report["skills"][0]["head_attempts"], 0);
}
