//! Tests for root-level skill discovery and stable identity (#895).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;
use std::process::Command;

fn harness(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_do-harness"));
    cmd.arg("--root").arg(root);
    cmd
}

fn run_cmd(cmd: &mut Command) -> (Option<i32>, String, String) {
    let output = cmd.output().expect("failed to run do-harness");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn write_skill(dir: &Path, name: &str, description: &str) {
    fs::create_dir_all(dir).expect("skill dir");
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {description}\n---\n\n# Body\n"),
    )
    .expect("SKILL.md");
}

fn write_root_skill(root: &Path, name: &str) {
    fs::write(
        root.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Root product skill\n---\n\n# Body\n"),
    )
    .expect("root SKILL.md");
}

#[test]
fn default_discovery_ignores_root_skill() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    write_skill(
        &root.join(".agents/skills/tooling"),
        "tooling",
        "A tooling skill",
    );
    write_root_skill(&root, "product");

    let (code, stdout, stderr) =
        run_cmd(harness(&root).args(["eval", "--list-skills", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        !stdout.contains("product"),
        "default discovery must not list the root skill: {stdout}"
    );
    assert!(stdout.contains("tooling"), "{stdout}");
}

#[test]
fn root_skill_flag_discovers_root_product_skill() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    write_skill(
        &root.join(".agents/skills/tooling"),
        "tooling",
        "A tooling skill",
    );
    write_root_skill(&root, "product");

    let (code, stdout, stderr) =
        run_cmd(harness(&root).args(["eval", "--list-skills", "--root-skill", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.contains("product"),
        "--root-skill must list the root product skill: {stdout}"
    );
}

#[test]
fn root_skill_only_ignores_nested_skills() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    write_skill(
        &root.join(".agents/skills/tooling"),
        "tooling",
        "A tooling skill",
    );
    write_root_skill(&root, "product");

    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--list-skills",
        "--root-skill-only",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("product"), "{stdout}");
    assert!(
        !stdout.contains("tooling"),
        "--root-skill-only must not list nested skills: {stdout}"
    );
}

#[test]
fn root_skill_only_without_root_skill_fails() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    write_skill(
        &root.join(".agents/skills/tooling"),
        "tooling",
        "A tooling skill",
    );

    let (code, _stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--list-skills",
        "--root-skill-only",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "missing root SKILL.md must be a usage error: {stderr}"
    );
    assert!(stderr.contains("SKILL.md"), "{stderr}");
}

#[test]
fn root_skill_include_root_narrows_to_product_when_no_skill_named() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    write_skill(
        &root.join(".agents/skills/tooling"),
        "tooling",
        "A tooling skill",
    );
    write_root_skill(&root, "product");

    // With --root-skill and no explicit --skill, only the product is listed
    // (a product selection must never silently grade a tooling skill).
    let (code, stdout, stderr) =
        run_cmd(harness(&root).args(["eval", "--list-skills", "--root-skill", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    // The JSON list should contain only the product skill.
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    let names = parsed.as_array().expect("array");
    assert_eq!(names.len(), 1, "expected only the product skill: {stdout}");
    assert_eq!(names[0].as_str().expect("string"), "product");
}

#[test]
fn name_collision_between_root_and_nested_fails() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    write_skill(&root.join(".agents/skills/dup"), "dup", "A tooling skill");
    write_root_skill(&root, "dup");

    let (code, _stdout, stderr) =
        run_cmd(harness(&root).args(["eval", "--list-skills", "--root-skill", "--format", "json"]));
    assert_eq!(
        code,
        Some(2),
        "name collision must be a usage error: {stderr}"
    );
    assert!(stderr.contains("collision"), "{stderr}");
}

#[test]
fn root_skill_without_frontmatter_name_fails() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(&root).expect("root");
    fs::write(root.join("SKILL.md"), "# No frontmatter here\n").expect("SKILL.md");

    let (code, _stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--list-skills",
        "--root-skill-only",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "missing frontmatter name must be a usage error: {stderr}"
    );
}

#[test]
fn explicit_skill_selection_works_with_root_skill() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    write_skill(
        &root.join(".agents/skills/tooling"),
        "tooling",
        "A tooling skill",
    );
    write_root_skill(&root, "product");

    // Explicitly naming the tooling skill should still work with --root-skill.
    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--list-skills",
        "--root-skill",
        "--skill",
        "tooling",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("tooling"), "{stdout}");
}

/// Writes a two-case fixture whose case 1 is a plain `absent:` check and case 2
/// asks for the product skill's guidance inside the trial workspace.
const ISOLATION_EVALS: &str = r#"{
  "skill_name": "product",
  "fixture_version": 2,
  "agent_inputs": [],
  "evals": [
    {
      "id": 1,
      "prompt": "keep the checkout out of the trial",
      "expected_output": "no product file",
      "files": [],
      "assertions": ["absent:.agents/skills/product/product/handler.txt"]
    },
    {
      "id": 2,
      "prompt": "see the guidance",
      "expected_output": "guidance present",
      "files": [],
      "assertions": ["exists:.agents/skills/product/SKILL.md"]
    }
  ]
}"#;

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) {}

#[test]
fn root_only_repository_grades_the_product() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join("evals")).expect("evals dir");
    write_root_skill(&root, "product");
    fs::write(
        root.join("evals/evals.json"),
        r#"{"skill_name":"product","fixture_version":2,"agent_inputs":[],"evals":[{"id":1,"prompt":"t","expected_output":"t","files":[],"assertions":["exists:.agents/skills/product/SKILL.md"]}]}"#,
    )
    .expect("evals.json");

    // No .agents/skills directory at all: the repository is the product skill.
    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--root-skill-only",
        "--no-lift",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    let report = &parsed.as_array().expect("array")[0];
    assert_eq!(report["name"].as_str(), Some("product"));
    assert_eq!(report["origin"].as_str(), Some("root"));
    assert_eq!(report["pass_rate"].as_f64(), Some(1.0), "{stdout}");
}

#[test]
fn root_skill_is_never_mirrored_as_the_repository() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join("evals")).expect("evals dir");
    fs::create_dir_all(root.join("product")).expect("product dir");
    fs::write(root.join("product/handler.txt"), "product code\n").expect("handler");
    write_root_skill(&root, "product");
    fs::write(root.join("evals/evals.json"), ISOLATION_EVALS).expect("evals.json");

    let (code, stdout, stderr) =
        run_cmd(harness(&root).args(["eval", "--root-skill-only", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    let report = &parsed.as_array().expect("array")[0];

    // The product file stayed out of the trial, so the skill's own guidance is
    // the only difference between the arms: 2/2 with, 1/2 without.
    assert_eq!(report["pass_rate"].as_f64(), Some(1.0), "{stdout}");
    assert_eq!(report["without_pass_rate"].as_f64(), Some(0.5), "{stdout}");
    assert_eq!(report["lift"].as_f64(), Some(0.5), "{stdout}");
    assert_eq!(
        report["lift_contaminated"].as_bool(),
        Some(false),
        "{stdout}"
    );
}

#[test]
fn mixed_repository_root_selection_grades_only_the_product() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(root.join("evals")).expect("evals dir");
    write_root_skill(&root, "product");
    fs::write(
        root.join("evals/evals.json"),
        r#"{"skill_name":"product","fixture_version":2,"agent_inputs":[],"evals":[{"id":1,"prompt":"t","expected_output":"t","files":[],"assertions":["exists:.agents/skills/product/SKILL.md"]}]}"#,
    )
    .expect("evals.json");

    // A tooling skill whose fixture fails loudly when it is graded.
    let tooling = root.join(".agents/skills/tooling");
    fs::create_dir_all(tooling.join("evals")).expect("tooling evals");
    write_skill(&tooling, "tooling", "A tooling skill");
    fs::write(
        tooling.join("evals/evals.json"),
        r#"{"skill_name":"tooling","evals":[{"id":1,"prompt":"t","expected_output":"t","files":[],"assertions":["exists:never-produced.txt"]}]}"#,
    )
    .expect("tooling evals.json");
    let failing = tooling.join("evals/walkthrough.sh");
    fs::write(&failing, "#!/bin/sh\nexit 7\n").expect("failing walkthrough");
    make_executable(&failing);

    // The default nested discovery still sees the tooling skill, and it fails.
    let (default_code, _stdout, default_stderr) =
        run_cmd(harness(&root).args(["eval", "--no-lift", "--format", "json"]));
    assert_eq!(
        default_code,
        Some(1),
        "the tooling skill fails on its own: {default_stderr}"
    );

    // Root selection grades the product alone and never the tooling skill.
    let (code, stdout, stderr) =
        run_cmd(harness(&root).args(["eval", "--root-skill", "--no-lift", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    let reports = parsed.as_array().expect("array");
    assert_eq!(reports.len(), 1, "only the product is graded: {stdout}");
    assert_eq!(reports[0]["name"].as_str(), Some("product"));
    assert_eq!(reports[0]["origin"].as_str(), Some("root"));
    assert_eq!(reports[0]["pass_rate"].as_f64(), Some(1.0), "{stdout}");
}
