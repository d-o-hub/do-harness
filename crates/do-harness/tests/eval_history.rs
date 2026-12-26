//! CLI contract for `do-harness eval --history` and `--compare` (#878).
//!
//! The identity is written by the real recording path, so these tests run two
//! real deterministic evals and then read the history back: a comparison that
//! only worked on seeded rows would prove nothing about what a run records.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;

mod support;

use support::harness;

#[cfg(unix)]
const EXEC_PERMS: u32 = 0o755;

/// One skill evaluated twice under the same conditions.
struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("repo");
        let skills_root = root.join(".agents/skills");
        let scripts = skills_root.join("skill-creator/scripts");
        fs::create_dir_all(&scripts).expect("create scripts dir");
        fs::copy(gate_script(), scripts.join("quick_validate.py")).expect("copy quick_validate.py");

        let skill_dir = skills_root.join(name);
        let evals_dir = skill_dir.join("evals");
        fs::create_dir_all(&evals_dir).expect("create evals dir");
        fs::write(
            skill_dir.join("SKILL.md"),
            format!(
                "---\nname: {name}\ndescription: A valid skill description that is comfortably longer than forty characters.\nlicense: MIT\n---\n\n# {name}\n"
            ),
        )
        .expect("write SKILL.md");
        fs::write(
            evals_dir.join("evals.json"),
            format!(
                r#"{{
  "skill_name": "{name}",
  "evals": [
    {{
      "id": 1,
      "prompt": "run test",
      "expected_output": "output",
      "files": [],
      "assertions": ["exists:result_ok.txt"]
    }}
  ]
}}"#
            ),
        )
        .expect("write evals.json");
        let walkthrough = evals_dir.join("walkthrough.sh");
        fs::write(&walkthrough, "#!/bin/sh\necho ok > result_ok.txt\nexit 0\n")
            .expect("write walkthrough.sh");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&walkthrough).expect("metadata").permissions();
            perms.set_mode(EXEC_PERMS);
            fs::set_permissions(&walkthrough, perms).expect("chmod +x");
        }
        Self { _temp: temp, root }
    }

    /// Runs one deterministic eval, with optional extra arguments.
    fn eval(&self, name: &str, extra: &[&str]) -> Output {
        let mut command = harness(&self.root);
        command.args(["eval", "--no-lift", "--skill", name, "--format", "json"]);
        command.args(extra);
        command.output().expect("spawn do-harness")
    }

    /// Runs `eval --history` with extra arguments.
    fn history(&self, extra: &[&str]) -> Output {
        let mut command = harness(&self.root);
        command.args(["eval", "--history", "--format", "json"]);
        command.args(extra);
        command.output().expect("spawn do-harness")
    }
}

/// The structure validator the eval gate shells out to, from this checkout.
fn gate_script() -> PathBuf {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    repo_root.join(".agents/skills/skill-creator/scripts/quick_validate.py")
}

/// Parses the report from stdout, asserting a clean exit.
fn report(output: &Output) -> Value {
    assert!(
        output.status.success(),
        "history exits 0: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("a single JSON report on stdout")
}

#[test]
fn two_runs_under_one_identity_compare() {
    let fixture = Fixture::new("history-skill");
    fixture.eval("history-skill", &[]);
    fixture.eval("history-skill", &[]);

    let report = report(&fixture.history(&["--compare"]));
    assert_eq!(report["schema"], 1);
    assert_eq!(report["status"], "reported");
    assert_eq!(report["counts"]["runs"], 2);
    assert_eq!(report["counts"]["pairs"], 1);
    let pair = &report["pairs"][0];
    assert_eq!(pair["skill"], "history-skill");
    assert_eq!(
        pair["verdict"], "no_change",
        "identical runs do not move the pass rate: {pair}"
    );
    assert_eq!(pair["subject_changed"], false);
    assert_eq!(
        report["runs"][0]["identity_digest"], report["runs"][1]["identity_digest"],
        "both runs recorded the same declared inputs"
    );
    assert!(
        report["runs"][0]["identity_version"] == 1,
        "the identity carries its schema version"
    );
}

#[test]
fn history_without_compare_lists_runs_only() {
    let fixture = Fixture::new("list-skill");
    fixture.eval("list-skill", &[]);
    let report = report(&fixture.history(&[]));
    assert_eq!(report["counts"]["runs"], 1);
    assert_eq!(report["pairs"].as_array().unwrap().len(), 0);
    assert_eq!(
        report["excluded"].as_array().unwrap().len(),
        0,
        "without --compare nothing is excluded"
    );
}

#[test]
fn a_changed_declared_input_is_excluded_and_named() {
    let fixture = Fixture::new("drift-skill");
    fixture.eval("drift-skill", &[]);
    // A guidance edit keeps the run comparable and moves the subject instead.
    let skill_md = fixture.root.join(".agents/skills/drift-skill/SKILL.md");
    let edited = format!(
        "{}\nExtra guidance line.\n",
        fs::read_to_string(&skill_md).expect("read SKILL.md")
    );
    fs::write(&skill_md, edited).expect("write SKILL.md");
    fixture.eval("drift-skill", &[]);

    let report = report(&fixture.history(&["--compare"]));
    assert_eq!(report["counts"]["pairs"], 1, "{report}");
    assert_eq!(
        report["pairs"][0]["subject_changed"], true,
        "the guidance edit is visible on a comparable pair: {report}"
    );
    assert_eq!(report["pairs"][0]["verdict"], "no_change");
}

#[test]
fn the_declared_model_is_part_of_the_identity() {
    let fixture = Fixture::new("model-skill");
    let agent = ["--agent-cmd", "printf ok > result_ok.txt"];
    for model in ["model-a", "model-b"] {
        let mut extra = agent.to_vec();
        extra.extend(["--agent-model", model]);
        let output = fixture.eval("model-skill", &extra);
        assert!(
            output.status.success(),
            "agent eval runs: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let report = report(&fixture.history(&["--compare"]));
    let runs = report["runs"].as_array().expect("runs array");
    assert_eq!(runs.len(), 2);
    assert_ne!(
        runs[0]["identity_digest"], runs[1]["identity_digest"],
        "a declared model change moves the identity digest: {report}"
    );
    assert_eq!(
        report["excluded"][0]["reason"], "identity_changed",
        "two models are not one comparable pair: {report}"
    );
    let detail = report["excluded"][0]["detail"].as_str().unwrap_or_default();
    assert!(
        detail.contains("agent.model"),
        "the changed field is named: {detail}"
    );
}

#[test]
fn an_empty_history_reports_empty() {
    let fixture = Fixture::new("empty-skill");
    let report = report(&fixture.history(&["--compare"]));
    assert_eq!(report["status"], "empty");
    assert_eq!(report["counts"]["runs"], 0);
    assert_eq!(report["counts"]["pairs"], 0);
}
