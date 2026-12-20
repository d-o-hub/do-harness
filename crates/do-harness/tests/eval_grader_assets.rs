//! Walkthrough ↔ grader-fixture contract tests.
//!
//! `evals/` is controller-owned: the workspace a walkthrough runs in never
//! contains it (see `eval_sandbox.rs`). A fixture a walkthrough needs must
//! therefore be read from the controller's copy — the directory the script
//! itself lives in — and never from the workspace.
//!
//! These tests pin both halves of the failure this contract caused: two
//! walkthroughs read fixtures out of the workspace copy of `evals/` and died on
//! `cp`, and a walkthrough that runs `init` measured the generic pack because
//! the workspace carried repository paths its skill text merely mentioned.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

mod support;

use support::{bin, harness};

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn gate_script() -> PathBuf {
    repo_root().join(".agents/skills/skill-creator/scripts/quick_validate.py")
}

fn write_file(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, contents).expect("write file");
}

fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path).expect("metadata").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).expect("chmod");
}

/// A repository with one skill, an optional walkthrough, and repository files
/// the skill's text names.
fn fixture(
    name: &str,
    skill_md: &str,
    evals_json: &str,
    walkthrough: Option<&str>,
    repo_files: &[(&str, &str)],
) -> Fixture {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    let skills_root = root.join(".agents/skills");
    fs::create_dir_all(skills_root.join("skill-creator/scripts")).expect("create scripts dir");
    fs::copy(
        gate_script(),
        skills_root.join("skill-creator/scripts/quick_validate.py"),
    )
    .expect("copy quick_validate.py");
    for (path, contents) in repo_files {
        write_file(&root.join(path), contents);
    }
    let skill_dir = skills_root.join(name);
    write_file(&skill_dir.join("SKILL.md"), skill_md);
    write_file(&skill_dir.join("evals/evals.json"), evals_json);
    if let Some(script) = walkthrough {
        let path = skill_dir.join("evals/walkthrough.sh");
        write_file(&path, script);
        make_executable(&path);
    }
    Fixture { _temp: temp, root }
}

fn skill_md(name: &str, body: &str) -> String {
    format!(
        "---\nname: {name}\ndescription: A valid skill description that is comfortably longer than forty characters.\nlicense: MIT\n---\n\n# {name}\n\n{body}\n"
    )
}

fn eval_json(root: &Path, skill: &str) -> (Option<i32>, Value, String) {
    let output = harness(root)
        .args(["eval", "--format", "json", "--no-lift", "--skill", skill])
        .output()
        .expect("spawn do-harness");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let parsed: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|err| panic!("stdout must parse as JSON: {err}\nstdout: {stdout}"));
    (output.status.code(), parsed, stderr)
}

/// The supported route: the walkthrough reads its own grader fixture through the
/// script's directory, and the workspace copy of `evals/` stays absent.
#[test]
fn a_walkthrough_reads_grader_fixtures_from_its_own_copy() {
    let script = r#"#!/usr/bin/env bash
set -euo pipefail
root="${DO_HARNESS_ROOT:?DO_HARNESS_ROOT required}"
grader="$(cd "$(dirname "$0")/.." && pwd)"
cp "$grader/evals/asset.txt" "$root/copied.txt"
if [ -e "$root/.agents/skills/fixture-skill/evals" ]; then
  echo "the workspace leaked the grader tree" >&2
  exit 1
fi
"#;
    let fx = fixture(
        "fixture-skill",
        &skill_md("fixture-skill", "Run the walkthrough."),
        r#"{"skill_name":"fixture-skill","evals":[{"id":1,"prompt":"p","expected_output":"o","files":[],"assertions":["walk:","contains:copied.txt|grader-asset","absent:.agents/skills/fixture-skill/evals"]}]}"#,
        Some(script),
        &[(
            ".agents/skills/fixture-skill/evals/asset.txt",
            "grader-asset\n",
        )],
    );
    // The fixture asset is written under the skill after the fixture helper
    // created the tree, so it lands in the controller copy only.
    let (code, report, stderr) = eval_json(&fx.root, "fixture-skill");
    assert_eq!(
        code,
        Some(0),
        "a walkthrough reading its own fixture must pass: {stderr}"
    );
    let report = &report.as_array().expect("array")[0];
    assert_eq!(report["pass_rate"], 1.0, "{}", report["line"]);
}

/// The defect this contract closes: a workspace built from paths the skill text
/// merely mentions makes `init` pick the generic pack, so a walkthrough that
/// proves greenfield adoption measures nothing. Declaring no repository inputs
/// keeps the workspace greenfield.
#[test]
fn a_declared_empty_input_set_keeps_init_greenfield() {
    let script = r#"#!/usr/bin/env bash
set -euo pipefail
"${DO_HARNESS_BIN:?}" --root "${DO_HARNESS_ROOT:?}" init --minimal >/dev/null
"#;
    let body = "Adopt the harness in an empty repository. Read docs/handbook.md.";
    let assertions = r#"["exists:Cargo.toml"]"#;
    let legacy = format!(
        r#"{{"skill_name":"init-skill","evals":[{{"id":1,"prompt":"p","expected_output":"o","files":[],"assertions":{assertions}}}]}}"#
    );
    let declared = format!(
        r#"{{"skill_name":"init-skill","fixture_version":2,"agent_inputs":[],"evals":[{{"id":1,"prompt":"p","expected_output":"o","files":[],"assertions":{assertions}}}]}}"#
    );

    let repo_files: [(&str, &str); 1] = [("docs/handbook.md", "handbook\n")];
    let derived = fixture(
        "init-skill",
        &skill_md("init-skill", body),
        &legacy,
        Some(script),
        &repo_files,
    );
    let (_, report, _) = eval_json(&derived.root, "init-skill");
    let report = &report.as_array().expect("array")[0];
    assert_eq!(
        report["pass_rate"], 0.0,
        "a derived workspace carries docs/ and makes init choose the generic pack: {}",
        report["line"]
    );

    let declared = fixture(
        "init-skill",
        &skill_md("init-skill", body),
        &declared,
        Some(script),
        &repo_files,
    );
    let (_, report, _) = eval_json(&declared.root, "init-skill");
    let report = &report.as_array().expect("array")[0];
    assert_eq!(
        report["pass_rate"], 1.0,
        "a fixture that declares no repository inputs leaves init greenfield: {}",
        report["line"]
    );
}

/// Whether a tool the repository's walkthroughs require is on PATH.
fn have_tool(tool: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {tool} >/dev/null 2>&1"))
        .status()
        .is_ok_and(|status| status.success())
}

/// The repository's own walkthroughs, run against the workspace the evaluator
/// builds: the skill without `evals/`, plus skill-creator's scripts. Both are
/// fixture scripts rather than harness code, so nothing else in the suite would
/// notice them reading a path the evaluator stopped mirroring.
#[test]
fn the_repository_walkthroughs_run_against_a_production_workspace() {
    let missing: Vec<&str> = ["jq", "git", "bash", "python3"]
        .into_iter()
        .filter(|tool| !have_tool(tool))
        .collect();
    if !missing.is_empty() {
        assert!(
            std::env::var_os("DO_HARNESS_REQUIRE_TOOLS").is_none(),
            "walkthrough tools missing under DO_HARNESS_REQUIRE_TOOLS=1: {missing:?}"
        );
        println!("SKIP: walkthrough tools missing: {missing:?}");
        return;
    }

    let root = repo_root();
    for name in ["pr-triage", "issue-to-pr"] {
        let temp = tempfile::tempdir().expect("tempdir");
        let workspace = temp.path().join("workspace");
        let skills = workspace.join(".agents/skills");
        fs::create_dir_all(&skills).expect("create skills dir");
        copy_dir_without(
            &root.join(".agents/skills").join(name),
            &skills.join(name),
            "evals",
        );
        fs::create_dir_all(skills.join("skill-creator")).expect("create skill-creator");
        copy_dir_without(
            &root.join(".agents/skills/skill-creator/scripts"),
            &skills.join("skill-creator/scripts"),
            "",
        );
        let walkthrough = root
            .join(".agents/skills")
            .join(name)
            .join("evals/walkthrough.sh");
        let output = bin::command("bash")
            .arg(&walkthrough)
            .current_dir(&workspace)
            .env("DO_HARNESS_ROOT", &workspace)
            .env("DO_HARNESS_BIN", env!("CARGO_BIN_EXE_do-harness"))
            .output()
            .expect("spawn walkthrough");
        assert!(
            output.status.success(),
            "{name}: walkthrough failed against the evaluator's workspace:\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// Copies `src` into `dest`, leaving out the top-level entry named `skip`.
fn copy_dir_without(src: &Path, dest: &Path, skip: &str) {
    fs::create_dir_all(dest).expect("create dest");
    for entry in fs::read_dir(src).expect("read dir") {
        let entry = entry.expect("dir entry");
        if !skip.is_empty() && entry.file_name() == skip {
            continue;
        }
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            copy_dir_without(&from, &to, "");
        } else {
            fs::copy(&from, &to).expect("copy file");
        }
    }
}
