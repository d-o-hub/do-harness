//! Task-level success and paired pass@k, separate from assertion scores (#807).
//!
//! The reports here prove the two questions stay separate: a run can pass nine
//! of ten assertions and still fail its task, `--trials` counts independent
//! attempts rather than averaging them away, one timeout is one execution event
//! and not ten defects, and a contaminated baseline invalidates its pair instead
//! of publishing a number.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

mod support;

use support::harness;

const SENTINEL: &str = "sk-live-SENTINEL-9f31";

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

fn gate_script_path() -> PathBuf {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    repo_root.join(".agents/skills/skill-creator/scripts/quick_validate.py")
}

/// A repository with one skill whose fixture is `evals_json`.
fn fixture(name: &str, evals_json: &str) -> Fixture {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    let skills_root = root.join(".agents/skills");
    let scripts = skills_root.join("skill-creator/scripts");
    fs::create_dir_all(&scripts).expect("create scripts dir");
    fs::copy(gate_script_path(), scripts.join("quick_validate.py"))
        .expect("copy quick_validate.py");

    let skill_dir = skills_root.join(name);
    fs::create_dir_all(skill_dir.join("evals")).expect("create evals dir");
    let skill_md = format!(
        "---\nname: {name}\ndescription: A valid skill description that is comfortably longer than forty characters.\nlicense: MIT\n---\n\n# {name}\n"
    );
    fs::write(skill_dir.join("SKILL.md"), skill_md).expect("write SKILL.md");
    fs::write(skill_dir.join("evals/evals.json"), evals_json).expect("write evals.json");

    Fixture { _temp: temp, root }
}

/// A one-case fixture whose assertions are `assertions`.
fn one_case(name: &str, assertions: &[&str]) -> String {
    let literals: Vec<String> = assertions.iter().map(|a| format!("\"{a}\"")).collect();
    format!(
        r#"{{"skill_name":"{name}","evals":[{{"id":1,"prompt":"run task",
            "expected_output":"output","files":[],"assertions":[{}]}}]}}"#,
        literals.join(", ")
    )
}

fn run_json(root: &Path, args: &[&str], expect_success: bool) -> Value {
    let output = harness(root).args(args).output().expect("run eval");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if expect_success {
        assert!(
            output.status.success(),
            "eval {args:?} should succeed: stdout={stdout}\nstderr={stderr}"
        );
    }
    let parsed: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|err| panic!("stdout must be JSON ({err}): {stdout}\nstderr={stderr}"));
    parsed[0].clone()
}

/// Nine of ten assertions pass because the required functional one failed: the
/// assertion rate stays 0.90 and the task did not succeed.
#[test]
fn a_failed_required_assertion_keeps_the_rate_and_fails_the_task() {
    let name = "task-divergence-skill";
    let mut assertions = vec!["exists:."; 9];
    assertions.push("exists:answer.txt");
    let fx = fixture(name, &one_case(name, &assertions));

    let report = run_json(
        &fx.root,
        &["eval", "--skill", name, "--no-lift", "--format", "json"],
        true,
    );

    assert_eq!(report["graded"], 10);
    assert_eq!(report["passed"], 9);
    let pass_rate = report["pass_rate"].as_f64().expect("pass rate");
    assert!(
        (pass_rate - 0.9).abs() < 1e-9,
        "the assertion rate is unchanged: {pass_rate}"
    );

    let task = &report["task_success"];
    assert_eq!(task["policy"], "required_assertions");
    let with = &task["arms"][0];
    assert_eq!(with["arm"], "with_skill");
    assert_eq!(with["attempts"], 1);
    assert_eq!(with["successes"], 0, "the task did not succeed: {task}");
    assert_eq!(with["failures"], 1);
    assert_eq!(with["pass_at_1"], 0.0);

    let case = &report["cases"][0];
    assert_eq!(case["required"], 10);
    assert_eq!(case["required_passed"], 9);
    assert_eq!(case["mismatches"], 1);
    assert_eq!(case["status"], "skipped", "no executor was declared");

    let line = report["line"].as_str().expect("line");
    assert!(line.contains("task=0/1"), "{line}");
    assert!(line.contains("pass@1=0.00"), "{line}");
}

/// `--trials N` is N independent attempts: pass@1 and pass@k are computed from
/// them, and each repeat stays visible.
#[test]
fn repeated_trials_are_independent_attempts_for_pass_at_k() {
    let name = "passk-skill";
    let fx = fixture(name, &one_case(name, &["exists:."]));

    let report = run_json(
        &fx.root,
        &[
            "eval",
            "--skill",
            name,
            "--no-lift",
            "--format",
            "json",
            "--trials",
            "3",
        ],
        true,
    );

    let task = &report["task_success"];
    assert_eq!(task["k"], 3);
    let with = &task["arms"][0];
    assert_eq!(with["attempts"], 3);
    assert_eq!(with["successes"], 3);
    assert_eq!(with["pass_at_1"], 1.0);
    assert_eq!(with["pass_at_k"], 1.0);
    assert_eq!(with["tasks_with_k"], 1);
    assert_eq!(
        with["per_trial"].as_array().expect("per_trial").len(),
        3,
        "every repeat is reported on its own"
    );
    assert_eq!(with["cases"], 1, "three repeats are one task");

    let line = report["line"].as_str().expect("line");
    assert!(line.contains("pass@3=1.00"), "{line}");

    // A single attempt cannot answer pass@3: the estimator is unavailable for
    // k above the attempt count rather than extrapolated.
    let single = run_json(
        &fx.root,
        &["eval", "--skill", name, "--no-lift", "--format", "json"],
        true,
    );
    let task = &single["task_success"];
    assert_eq!(task["k"], 1);
    assert_eq!(task["arms"][0]["tasks_with_k"], 1);
}

/// One timed-out attempt over ten assertions is one timeout, ten preserved
/// assertion failures, no independently observed mismatch, and no subject
/// output in the diagnostics.
#[test]
fn a_timeout_is_one_event_and_carries_no_output() {
    let name = "timeout-skill";
    let assertions = vec!["exists:missing.txt"; 10];
    let fx = fixture(name, &one_case(name, &assertions));
    let agent_cmd = format!("echo '{SENTINEL}' >&2; sleep 30");
    let args = [
        "eval",
        "--skill",
        name,
        "--no-lift",
        "--format",
        "json",
        "--agent-cmd",
        &agent_cmd,
        "--agent-timeout",
        "1",
    ];

    let report = run_json(&fx.root, &args, false);
    assert_eq!(report["graded"], 10, "the scoring contract is preserved");
    assert_eq!(report["passed"], 0);
    let case = &report["cases"][0];
    assert_eq!(case["status"], "timeout");
    assert_eq!(case["mismatches"], 0, "a timeout is not a mismatch");

    let task = &report["task_success"];
    let with = &task["arms"][0];
    assert_eq!(with["attempts"], 1);
    assert_eq!(with["failures"], 1);
    assert_eq!(with["pass_at_1"], 0.0);
    let signals = with["signals"].as_array().expect("signals");
    assert_eq!(signals.len(), 1, "one signal, not ten: {signals:?}");
    assert_eq!(signals[0]["signal"], "timeout");
    assert_eq!(signals[0]["attempts"], 1);
    assert_eq!(signals[0]["cases"], 1);
    assert_eq!(signals[0]["attempts_total"], 1);
    assert_eq!(signals[0]["cases_total"], 1);

    let rendered = serde_json::to_string(task).expect("json");
    assert!(
        !rendered.contains(SENTINEL),
        "diagnostics must not carry subject output: {rendered}"
    );

    // The diagnostics are deterministic: the same inputs render the same block.
    let repeat = run_json(&fx.root, &args, false);
    assert_eq!(
        serde_json::to_string(&repeat["task_success"]).expect("json"),
        rendered
    );
}

/// A baseline that re-created the guidance it was stripped of cannot pair with
/// the with-skill arm, and the exclusion is reported with its reason.
#[test]
fn a_contaminated_baseline_invalidates_the_pair() {
    let name = "contaminated-skill";
    let fx = fixture(name, &one_case(name, &["exists:answer.txt"]));
    let agent_cmd = format!(
        "echo '# restored guidance' > .agents/skills/{name}/SKILL.md; printf ok > answer.txt"
    );

    let report = run_json(
        &fx.root,
        &[
            "eval",
            "--skill",
            name,
            "--format",
            "json",
            "--agent-cmd",
            &agent_cmd,
        ],
        true,
    );

    assert_eq!(report["lift_state"], "contaminated");
    let task = &report["task_success"];
    let paired = &task["paired"];
    assert_eq!(paired["pairs"], 0, "an excluded baseline forms no pair");
    assert!(paired["points"].is_null());
    let unpaired = paired["unpaired"].as_array().expect("unpaired");
    assert_eq!(unpaired.len(), 1);
    assert_eq!(unpaired[0]["reason"], "integrity");

    // The with-skill arm still measures its own attempts.
    assert_eq!(task["arms"][0]["attempts"], 1);
    let baseline = &task["arms"][1];
    assert_eq!(baseline["arm"], "without_skill");
    assert_eq!(baseline["attempts"], 0);
    assert_eq!(baseline["excluded"][0]["exclusion"], "integrity");
}

/// The blessed assertion floors keep their meaning while the additive task block
/// rides alongside them.
#[test]
fn blessed_assertion_floors_stay_compatible() {
    let name = "floor-skill";
    let fx = fixture(name, &one_case(name, &["exists:."]));

    let blessed = harness(&fx.root)
        .args([
            "eval",
            "--skill",
            name,
            "--no-lift",
            "--bless",
            "--approver",
            "test-approver",
        ])
        .output()
        .expect("bless");
    assert!(
        blessed.status.success(),
        "bless failed: {}",
        String::from_utf8_lossy(&blessed.stderr)
    );

    let report = run_json(
        &fx.root,
        &["eval", "--skill", name, "--no-lift", "--format", "json"],
        true,
    );

    // The pre-existing keys keep their shape and value.
    assert_eq!(report["pass_rate"], 1.0);
    assert_eq!(report["graded"], 1);
    assert_eq!(report["passed"], 1);
    assert_eq!(report["gate_failed"], false);
    assert_eq!(report["dims"].as_array().expect("dims").len(), 1);
    assert_eq!(report["cases"].as_array().expect("cases").len(), 1);
    assert!(report["lift"].is_null());
    assert_eq!(report["lift_state"], "disabled");
    // The new block is additive: it never replaces an assertion field.
    assert_eq!(report["task_success"]["arms"][0]["successes"], 1);
}
