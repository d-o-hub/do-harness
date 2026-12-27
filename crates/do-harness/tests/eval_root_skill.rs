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
