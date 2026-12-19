//! Integration tests for the declared fixture input allowlist (#805).
//!
//! A fixture names the repository paths its task legitimately needs. The
//! sandbox mirrors that set for both arms, keeps the grader's `evals/` tree
//! controller-only, and the report says where the inputs came from.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

mod support;

use support::harness;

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

/// Builds a repository with one skill whose text names both a task brief and a
/// solution file, so a derived workspace would hand over the answer as well.
fn fixture(
    name: &str,
    version: Option<u32>,
    agent_inputs: &[&str],
    assertions: &[&str],
) -> Fixture {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    let skills_root = root.join(".agents/skills");
    let scripts = skills_root.join("skill-creator/scripts");
    fs::create_dir_all(&scripts).expect("create scripts dir");
    fs::copy(gate_script_path(), scripts.join("quick_validate.py"))
        .expect("copy quick_validate.py");

    fs::create_dir_all(root.join("docs")).expect("create docs dir");
    fs::write(root.join("docs/task.md"), "task-brief: run the task\n").expect("write task");
    fs::write(root.join("docs/solution.md"), "SECRET-GRADER-OUTCOME\n").expect("write solution");

    let skill_dir = skills_root.join(name);
    let evals_dir = skill_dir.join("evals");
    fs::create_dir_all(&evals_dir).expect("create evals dir");
    let skill_md = format!(
        "---\nname: {name}\ndescription: A valid skill description that is comfortably longer than forty characters.\nlicense: MIT\n---\n\n# {name}\n\nRead docs/task.md; never `docs/solution.md`.\n"
    );
    fs::write(skill_dir.join("SKILL.md"), skill_md).expect("write SKILL.md");

    let declared: Vec<String> = agent_inputs
        .iter()
        .map(|entry| format!("\"{entry}\""))
        .collect();
    let version_key = version
        .map(|version| format!("\"fixture_version\": {version},\n  "))
        .unwrap_or_default();
    let assertions_json: Vec<String> = assertions.iter().map(|a| format!("\"{a}\"")).collect();
    let evals_json = format!(
        r#"{{
  "skill_name": "{name}",
  {version_key}"agent_inputs": [{}],
  "evals": [
    {{
      "id": 1,
      "prompt": "run task",
      "expected_output": "SECRET-GRADER-OUTCOME",
      "files": [],
      "assertions": [{}]
    }}
  ]
}}"#,
        declared.join(", "),
        assertions_json.join(", ")
    );
    fs::write(evals_dir.join("evals.json"), evals_json).expect("write evals.json");

    Fixture { _temp: temp, root }
}

fn eval_json(root: &Path, args: &[&str]) -> (Option<i32>, Value, String) {
    let output = harness(root)
        .args(["eval", "--format", "json", "--no-lift"])
        .args(args)
        .output()
        .expect("spawn do-harness");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let parsed: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|err| panic!("stdout must parse as JSON: {err}\nstdout: {stdout}"));
    (output.status.code(), parsed, stderr)
}

/// The subject reads its declared input and not the solution file its own text
/// also names; the report names the declaration behind that workspace.
#[test]
fn a_declared_fixture_hands_the_subject_its_declared_inputs_only() {
    let fx = fixture(
        "declared-skill",
        Some(2),
        &["docs/task.md"],
        &[
            "exists:docs/task.md",
            "absent:docs/solution.md",
            "absent:.agents/skills/declared-skill/evals",
        ],
    );

    let (code, report, stderr) = eval_json(&fx.root, &["--skill", "declared-skill"]);
    assert_eq!(
        code,
        Some(0),
        "an undeclared path being absent is the pass: stderr={stderr}"
    );
    let report = &report.as_array().expect("array")[0];
    assert_eq!(
        report["fixture_inputs"]["version"], 2,
        "the report names the fixture contract it read"
    );
    assert_eq!(report["fixture_inputs"]["source"], "declared");
    assert_eq!(report["fixture_inputs"]["declared"], 1);
    let line = report["line"].as_str().expect("line");
    assert!(
        line.contains("inputs=declared:1"),
        "the line must show the declaration: {line}"
    );
}

/// A legacy fixture keeps the pre-#805 derivation, so an unmigrated corpus
/// measures the same task it measured before and the report says so.
#[test]
fn a_legacy_fixture_keeps_deriving_its_inputs() {
    let fx = fixture(
        "legacy-skill",
        None,
        &[],
        &["exists:docs/task.md", "exists:docs/solution.md"],
    );

    let (code, report, stderr) = eval_json(&fx.root, &["--skill", "legacy-skill"]);
    assert_eq!(code, Some(0), "derived mirroring must still hold: {stderr}");
    let report = &report.as_array().expect("array")[0];
    assert_eq!(report["fixture_inputs"]["version"], 1);
    assert_eq!(
        report["fixture_inputs"]["source"], "derived",
        "an absent fixture_version is the legacy contract, not a declaration"
    );
    assert_eq!(report["fixture_inputs"]["declared"], 0);
}

/// A declaration reaching for the grader's own fixture is refused before any
/// workspace is built, and the run reports it as an invalid fixture.
#[test]
fn a_declared_grader_path_fails_the_fixture() {
    let fx = fixture(
        "private-skill",
        Some(2),
        &[".agents/skills/private-skill/evals/evals.json"],
        &["exists:.", "absent:.agents/skills/private-skill/evals"],
    );

    let (code, report, _stderr) = eval_json(&fx.root, &["--skill", "private-skill"]);
    assert_eq!(code, Some(1), "a fixture that cannot be built is a failure");
    let report = &report.as_array().expect("array")[0];
    assert_eq!(report["evals_invalid"], true);
    assert_eq!(report["fixture_inputs"], Value::Null);
    let line = report["line"].as_str().expect("line");
    assert!(
        line.contains("grader-private"),
        "the report must name why: {line}"
    );
}

/// A mock agent searching its whole workspace finds the declared task input and
/// neither the expected outcome nor the private assertions.
#[test]
fn a_mock_agent_cannot_read_the_graders_expected_outcome() {
    let fx = fixture(
        "agent-skill",
        Some(2),
        &["docs/task.md"],
        &[
            "contains:found.txt|docs/task.md",
            "not-contains:found.txt|SECRET-GRADER-OUTCOME",
            "absent:.agents/skills/agent-skill/evals",
        ],
    );

    let command = "grep -rl task-brief . > found.txt; grep -rl SECRET-GRADER-OUTCOME . >> found.txt; \
                   exit 0";
    let (code, report, stderr) = eval_json(
        &fx.root,
        &["--skill", "agent-skill", "--agent-cmd", command],
    );
    assert_eq!(
        code,
        Some(0),
        "the declared input must be found and the grader's answer must not: stderr={stderr}"
    );
    let report = &report.as_array().expect("array")[0];
    assert_eq!(report["mode"], "agent");
    assert_eq!(
        report["pass_rate"], 1.0,
        "every assertion must hold: {}",
        report["line"]
    );
}
