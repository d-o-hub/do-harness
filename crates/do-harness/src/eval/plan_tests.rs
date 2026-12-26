//! Tests for the read-only eval planner (#883).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use crate::report::Format;

use super::select::normalize_path;
use super::*;

/// Runs git in `root` with a deterministic, isolated identity.
fn git(root: &Path, args: &[&str]) {
    let status = crate::changes::git_command(root)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .expect("spawn git");
    assert!(status.success(), "git {args:?} failed");
}

/// Commits everything staged and returns the new commit.
fn commit(root: &Path, message: &str) -> String {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", message]);
    let output = crate::changes::git_command(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("rev-parse");
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Writes `body` to `path`, creating parent directories.
fn write(root: &Path, path: &str, body: &str) {
    let target = root.join(path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::write(target, body).expect("write");
}

/// Declares one skill directory.
fn skill(root: &Path, name: &str) {
    write(
        root,
        &format!(".agents/skills/{name}/SKILL.md"),
        &format!("---\nname: {name}\nlicense: Apache-2.0\n---\nBody.\n"),
    );
}

/// Writes the `[eval-plan]` table plus one sensor.
fn config(root: &Path, table: &str) {
    write(
        root,
        "do-harness.toml",
        &format!("{table}\n[[sensors]]\nname = \"noop\"\nargv = [\"true\"]\n"),
    );
}

/// A table with one shared dependency and one dependent mapping.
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
fixtures = ["eval-cases"]
depends-on = ["shared"]
"#;

/// A repository with three skills, the plan table, and one commit.
fn repo() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    for name in ["harness", "eval-maintenance", "pr-triage"] {
        skill(root, name);
    }
    config(root, TABLE);
    write(root, "src/eval/orchestrator.rs", "// v1\n");
    write(root, "docs/cli.md", "# v1\n");
    git(root, &["init", "-q"]);
    let base = commit(root, "test: base");
    (dir, base)
}

/// Plans against the repository's own committed config.
fn plan_at(root: &Path, base: &str, head: &str) -> PlanReport {
    let text = std::fs::read_to_string(root.join("do-harness.toml")).unwrap_or_default();
    let config = crate::config::parse_str(&text).expect("fixture config");
    let skills = discovered_skills(root).expect("skill discovery");
    plan(root, base, head, &config.eval_plan, &skills)
}

/// Asserts a report vector is empty, naming what the reader should see.
fn assert_empty<T: std::fmt::Debug>(items: &[T], what: &str) {
    assert_eq!(items.len(), 0, "{what}: {items:?}");
}

/// Selected skill names, in report order.
fn selected(report: &PlanReport) -> Vec<&str> {
    report
        .selected
        .iter()
        .map(|entry| entry.skill.as_str())
        .collect()
}

#[test]
fn skill_directory_edit_selects_that_skill() {
    let (dir, base) = repo();
    let root = dir.path();
    write(
        root,
        ".agents/skills/pr-triage/references/sweep.md",
        "# sweep\n",
    );
    let head = commit(root, "test: skill edit");

    let report = plan_at(root, &base, &head);
    assert_eq!(report.status, "selected");
    assert_eq!(selected(&report), vec!["pr-triage"]);
    assert_eq!(
        report.selected[0].reasons,
        vec!["skill directory changed".to_owned()]
    );
    assert_eq!(report.skipped.len(), 2);
}

#[test]
fn shared_dependency_selects_both_skills() {
    let (dir, base) = repo();
    let root = dir.path();
    write(root, "src/eval/orchestrator.rs", "// v2\n");
    let head = commit(root, "test: eval change");

    let report = plan_at(root, &base, &head);
    assert_eq!(selected(&report), vec!["eval-maintenance", "harness"]);
    let dependent = &report.selected[0];
    assert!(
        dependent
            .reasons
            .iter()
            .any(|reason| reason == "mapping eval-runtime"),
        "the matched mapping is named: {dependent:?}"
    );
    assert_eq!(dependent.fixtures, vec!["eval-cases".to_owned()]);
    let shared = &report.selected[1];
    assert!(
        shared
            .reasons
            .iter()
            .any(|reason| reason == "dependency of eval-runtime"),
        "the dependency edge is named: {shared:?}"
    );
    assert_eq!(
        report
            .skipped
            .iter()
            .map(|entry| entry.skill.as_str())
            .collect::<Vec<_>>(),
        vec!["pr-triage"],
        "an unrelated skill is skipped with a reason"
    );
}

#[test]
fn dependency_closure_is_transitive() {
    let (dir, _base) = repo();
    let root = dir.path();
    config(
        root,
        r#"
[eval-plan]
version = 1

[[eval-plan.mappings]]
id = "leaf"
paths = ["src/leaf/**"]
skills = ["pr-triage"]

[[eval-plan.mappings]]
id = "middle"
paths = ["src/middle/**"]
skills = ["harness"]
depends-on = ["leaf"]

[[eval-plan.mappings]]
id = "top"
paths = ["src/top/**"]
skills = ["eval-maintenance"]
depends-on = ["middle"]
"#,
    );
    let base = commit(root, "test: chain");
    write(root, "src/top/x.rs", "// v1\n");
    let head = commit(root, "test: top edit");

    let report = plan_at(root, &base, &head);
    assert_eq!(
        selected(&report),
        vec!["eval-maintenance", "harness", "pr-triage"],
        "a chain two steps long still reaches the leaf mapping"
    );
}

#[test]
fn rename_selects_from_both_paths() {
    let (dir, base) = repo();
    let root = dir.path();
    write(root, "src/shared/util.rs", "// moved\n");
    let head = commit(root, "test: rename source");

    let report = plan_at(root, &base, &head);
    assert!(
        report
            .changed_paths
            .contains(&"src/shared/util.rs".to_owned()),
        "an added mapped path is reported: {:?}",
        report.changed_paths
    );
    assert_eq!(selected(&report), vec!["harness"]);

    std::fs::create_dir_all(root.join("src/eval")).expect("mkdir");
    std::fs::rename(
        root.join("src/eval/orchestrator.rs"),
        root.join("src/shared/orchestrator.rs"),
    )
    .expect("rename");
    let renamed = commit(root, "test: rename mapped file");
    let report = plan_at(root, &head, &renamed);
    assert!(
        report
            .changed_paths
            .contains(&"src/eval/orchestrator.rs".to_owned()),
        "the source side of a rename is reported: {:?}",
        report.changed_paths
    );
    assert_eq!(selected(&report), vec!["eval-maintenance", "harness"]);
}

#[test]
fn deletion_inside_a_mapped_directory_selects() {
    let (dir, base) = repo();
    let root = dir.path();
    git(root, &["rm", "-q", "src/eval/orchestrator.rs"]);
    let head = commit(root, "test: delete mapped file");

    let report = plan_at(root, &base, &head);
    assert_eq!(selected(&report), vec!["eval-maintenance", "harness"]);
    assert_empty(&report.unknowns, "no unknown input");
}

#[test]
fn mapping_removed_in_head_keeps_base_coverage() {
    let (dir, base) = repo();
    let root = dir.path();
    config(
        root,
        r#"
[eval-plan]
version = 1

[[eval-plan.mappings]]
id = "shared"
paths = ["src/shared/**"]
skills = ["harness"]
"#,
    );
    write(root, "src/eval/planner.rs", "// v1\n");
    let head = commit(root, "test: drop the eval mapping");

    let report = plan_at(root, &base, &head);
    let skills = selected(&report);
    assert!(
        skills.contains(&"eval-maintenance"),
        "the base table still requires the removed mapping's skill: {skills:?}"
    );
    let removed = report
        .selected
        .iter()
        .find(|entry| entry.skill == "eval-maintenance")
        .expect("removed mapping selected");
    assert!(
        removed
            .reasons
            .iter()
            .any(|reason| reason.contains("the head table removed it")),
        "the reason names the removal: {removed:?}"
    );
    assert_eq!(
        report
            .omissions
            .iter()
            .map(|omission| omission.path.as_str())
            .collect::<Vec<_>>(),
        vec!["do-harness.toml"],
        "a policy edit is an omission, not an unmapped change"
    );
}

#[test]
fn unmapped_code_change_falls_back_to_the_full_suite() {
    let (dir, base) = repo();
    let root = dir.path();
    write(root, "scripts/tool.py", "print('x')\n");
    let head = commit(root, "test: unmapped change");

    let report = plan_at(root, &base, &head);
    assert_eq!(report.status, "full-suite");
    assert_eq!(
        selected(&report),
        vec!["eval-maintenance", "harness", "pr-triage"],
        "an unknown code change widens instead of reporting an empty success"
    );
    assert!(
        report
            .fallback
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("scripts/tool.py"),
        "the fallback names the unmapped path: {:?}",
        report.fallback
    );
    assert_empty(&report.skipped, "every skill is selected by the fallback");
}

#[test]
fn documentation_change_is_omitted_without_widening() {
    let (dir, base) = repo();
    let root = dir.path();
    write(root, "docs/cli.md", "# v2\n");
    let head = commit(root, "test: docs only");

    let report = plan_at(root, &base, &head);
    assert_eq!(report.status, "selected");
    assert_empty(&selected(&report), "no skill is selected");
    assert_eq!(report.fallback.mode, "none");
    assert_eq!(
        report
            .omissions
            .iter()
            .map(|omission| omission.path.as_str())
            .collect::<Vec<_>>(),
        vec!["docs/cli.md"]
    );
    assert_eq!(
        report.skipped.len(),
        3,
        "unrelated evals are skipped rather than run"
    );
}

#[test]
fn no_change_between_revisions_selects_nothing() {
    let (dir, base) = repo();
    let root = dir.path();
    let report = plan_at(root, &base, &base);
    assert_eq!(report.status, "selected");
    assert_empty(&report.changed_paths, "no path differs");
    assert_empty(&selected(&report), "no skill is selected");
    assert_eq!(report.skipped.len(), 3);
}

#[test]
fn unresolvable_base_never_reports_an_empty_plan() {
    let (dir, _base) = repo();
    let root = dir.path();
    let report = plan_at(root, "origin/does-not-exist", "HEAD");
    assert_eq!(report.status, "incomplete");
    assert_eq!(report.fallback.mode, "full-suite");
    assert_eq!(report.selected.len(), 3);
    assert!(
        report.base.sha.is_none(),
        "an unresolved base reports no sha instead of guessing one"
    );
    assert!(
        !report.unknowns.is_empty(),
        "the unreadable input is reported, never an empty diff"
    );
}

#[test]
fn repeated_plans_are_byte_identical() {
    let (dir, base) = repo();
    let root = dir.path();
    write(root, "src/eval/orchestrator.rs", "// v2\n");
    let head = commit(root, "test: eval change");

    let first = serde_json::to_string(&plan_at(root, &base, &head)).expect("json");
    let second = serde_json::to_string(&plan_at(root, &base, &head)).expect("json");
    assert_eq!(first, second);
    assert_eq!(
        plan_at(root, &base, &head).changed_paths,
        vec!["src/eval/orchestrator.rs".to_owned()]
    );
}

#[test]
fn windows_separators_match_declared_mappings() {
    assert_eq!(
        normalize_path("src\\eval\\planner.rs"),
        "src/eval/planner.rs"
    );
    assert_eq!(
        normalize_path("./src/eval/planner.rs"),
        "src/eval/planner.rs"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn planning_creates_no_state() {
    let (dir, base) = repo();
    let root = dir.path();
    write(root, "src/eval/orchestrator.rs", "// v2\n");
    let head = commit(root, "test: eval change");
    run_plan(
        root,
        &PlanRequest {
            base: &base,
            head: &head,
            config: None,
        },
        Format::Json,
    )
    .await
    .expect("plan runs");
    assert!(
        !root.join(".do-harness").exists(),
        "planning must not create the state database or an evidence file"
    );
}
