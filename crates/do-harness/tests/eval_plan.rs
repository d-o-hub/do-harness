//! CLI contract for `do-harness eval --plan`: exit codes, JSON shape, and the
//! read-only guarantee.
//!
//! Planning is a query, so the exit code stays `0` whatever it can bound: an
//! unreadable base widens the report to the full suite instead of failing a
//! build the way a check would. A malformed invocation is still a usage error.

#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "support/bin.rs"]
mod bin;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::{TempDir, tempdir};

/// The plan table the fixtures declare: one shared dependency, one dependent.
const TABLE: &str = r#"
[eval-plan]
version = 1

[[eval-plan.mappings]]
id = "shared"
paths = ["src/shared/**"]
skills = ["harness"]

[[eval-plan.mappings]]
id = "eval-runtime"
paths = ["src/eval/**"]
skills = ["eval-maintenance"]
depends-on = ["shared"]
"#;

/// A git repository with three skills, a shared helper and a mapped module.
struct Sandbox {
    _dir: TempDir,
    root: PathBuf,
    /// The commit every test plans against.
    base: String,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let root = dir.path().to_path_buf();
        for name in ["harness", "eval-maintenance", "pr-triage"] {
            write(
                &root,
                &format!(".agents/skills/{name}/SKILL.md"),
                &format!("---\nname: {name}\nlicense: Apache-2.0\n---\nBody.\n"),
            );
        }
        let mut config = String::from(TABLE);
        config.push_str("\n[[sensors]]\nname = \"noop\"\nargv = [\"true\"]\n");
        write(&root, "do-harness.toml", &config);
        write(&root, "src/eval/orchestrator.rs", "// v1\n");
        write(&root, "src/shared/util.rs", "// v1\n");
        Self::git(&root, &["init", "-q"]);
        let mut sandbox = Self {
            _dir: dir,
            root,
            base: String::new(),
        };
        sandbox.base = sandbox.commit("test: base");
        sandbox
    }

    fn git(root: &Path, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(root)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }

    /// Commits everything and returns the new commit.
    fn commit(&self, message: &str) -> String {
        Self::git(&self.root, &["add", "-A"]);
        Self::git(&self.root, &["commit", "-qm", message]);
        let output = Command::new("git")
            .current_dir(&self.root)
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// Runs `eval --plan --base <base> --format json`.
    fn plan(&self, base: &str) -> Output {
        self.plan_args(&["--plan", "--base", base, "--format", "json"])
    }

    /// Runs `eval --plan` with extra arguments in text format.
    fn plan_args(&self, args: &[&str]) -> Output {
        bin::harness()
            .arg("--root")
            .arg(&self.root)
            .arg("eval")
            .args(args)
            .output()
            .unwrap()
    }
}

/// Writes `body` at `path` under `root`.
fn write(root: &Path, path: &str, body: &str) {
    let target = root.join(path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(target, body).unwrap();
}

/// Parses the plan report from stdout.
fn report(output: &Output) -> serde_json::Value {
    assert!(
        output.status.success(),
        "planning exits 0: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("a single JSON report on stdout")
}

#[test]
fn plan_reports_the_selected_skill_for_a_mapped_change() {
    let sandbox = Sandbox::new();
    write(&sandbox.root, "src/eval/orchestrator.rs", "// v2\n");
    sandbox.commit("test: mapped change");

    let report = report(&sandbox.plan(&sandbox.base));
    assert_eq!(report["schema"], 1);
    assert_eq!(report["status"], "selected");
    assert_eq!(
        report["selected"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["skill"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["eval-maintenance", "harness"],
        "the mapped skill and its shared dependency are selected"
    );
    assert!(
        !sandbox.root.join(".do-harness").exists(),
        "planning writes no state"
    );
}

#[test]
fn plan_widens_an_unmapped_change_to_the_full_suite() {
    let sandbox = Sandbox::new();
    write(&sandbox.root, "scripts/tool.py", "print('x')\n");
    sandbox.commit("test: unmapped");

    let report = report(&sandbox.plan(&sandbox.base));
    assert_eq!(report["status"], "full-suite");
    assert_eq!(report["fallback"]["mode"], "full-suite");
    assert_eq!(report["selected"].as_array().unwrap().len(), 3);
    assert!(
        report["fallback"]["reason"]
            .as_str()
            .unwrap()
            .contains("scripts/tool.py")
    );
}

#[test]
fn plan_reports_incomplete_evidence_for_an_unresolvable_base() {
    let sandbox = Sandbox::new();
    let report = report(&sandbox.plan("origin/does-not-exist"));
    assert_eq!(report["status"], "incomplete");
    assert!(report["base"]["sha"].is_null());
    assert!(
        !report["unknowns"].as_array().unwrap().is_empty(),
        "an unreadable base is named, never read as an empty diff"
    );
}

#[test]
fn plan_without_a_base_is_a_usage_error() {
    let sandbox = Sandbox::new();
    let output = sandbox.plan_args(&["--plan"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "--plan requires --base: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn plan_refuses_to_bless_or_drift() {
    let sandbox = Sandbox::new();
    for conflicting in ["--bless", "--drift"] {
        let output = sandbox.plan_args(&["--plan", "--base", "HEAD", conflicting]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "`{conflicting}` conflicts with --plan: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn plan_text_names_the_comparison_and_the_selection() {
    let sandbox = Sandbox::new();
    write(&sandbox.root, "src/shared/util.rs", "// v2\n");
    sandbox.commit("test: shared change");

    let output = sandbox.plan_args(&["--plan", "--base", &sandbox.base.clone()]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("comparison merge-base"), "{text}");
    assert!(text.contains("mapping shared"), "{text}");
    assert!(text.contains("planning only"), "{text}");
}
