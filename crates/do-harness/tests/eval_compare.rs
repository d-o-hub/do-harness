//! Tests for `do-harness eval compare` revision comparison (#884).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::similar_names)]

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

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

/// Creates a git repository with an initial commit containing a skill.
fn setup_repo_with_skill(root: &Path, skill_name: &str, case_id: i64) {
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    let skill_dir = root.join(".agents/skills").join(skill_name);
    fs::create_dir_all(skill_dir.join("evals")).expect("evals dir");
    fs::write(
        skill_dir.join("SKILL.md"),
        format!("---\nname: {skill_name}\ndescription: Test skill\n---\n\n# Body\n"),
    )
    .expect("SKILL.md");
    fs::write(
        skill_dir.join("evals/evals.json"),
        format!(
            r#"{{"skill_name":"{skill_name}","evals":[{{"id":{case_id},"prompt":"test","expected_output":"test","files":[],"assertions":[]}}]}}"#
        ),
    )
    .expect("evals.json");

    git(root, &["init"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "initial"]);
}

#[test]
fn compare_requires_base_revision() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    fs::create_dir_all(&root).expect("root");

    let (code, _stdout, stderr) =
        run_cmd(harness(&root).args(["eval", "--compare-revisions", "--format", "json"]));
    assert_eq!(
        code,
        Some(2),
        "missing --compare-base must be a usage error: {stderr}"
    );
}

#[test]
fn compare_with_unresolvable_base_fails() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    let (code, _stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "nonexistent-branch",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "unresolvable base must be a usage error: {stderr}"
    );
    assert!(stderr.contains("nonexistent-branch"), "{stderr}");
}

#[test]
fn compare_same_revision_reports_no_transitions() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    assert_eq!(parsed["schema"].as_u64().expect("schema"), 1);
    assert_eq!(parsed["status"].as_str().expect("status"), "compared");
}

#[test]
fn compare_detects_case_added_in_head() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    // Add a second case in a new commit.
    let skill_dir = root.join(".agents/skills/test-skill");
    fs::write(
        skill_dir.join("evals/evals.json"),
        r#"{"skill_name":"test-skill","evals":[{"id":1,"prompt":"test","expected_output":"test","files":[],"assertions":[]},{"id":2,"prompt":"new","expected_output":"new","files":[],"assertions":[]}]}"#,
    )
    .expect("evals.json");
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-m", "add case 2"]);

    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    // Case 2 exists only in head, so the comparison is inconclusive.
    assert_eq!(parsed["status"].as_str().expect("status"), "inconclusive");
    let transitions = parsed["transitions"].as_array().expect("transitions");
    let missing_in_base = transitions.iter().any(|t| {
        t["verdict"].as_str() == Some("missing_in_base") && t["case_id"].as_i64() == Some(2)
    });
    assert!(
        missing_in_base,
        "case 2 should be reported as missing_in_base: {stdout}"
    );
}

#[test]
fn compare_detects_case_removed_in_head() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    // Add a second case, commit, then remove it.
    let skill_dir = root.join(".agents/skills/test-skill");
    fs::write(
        skill_dir.join("evals/evals.json"),
        r#"{"skill_name":"test-skill","evals":[{"id":1,"prompt":"test","expected_output":"test","files":[],"assertions":[]},{"id":2,"prompt":"new","expected_output":"new","files":[],"assertions":[]}]}"#,
    )
    .expect("evals.json");
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-m", "add case 2"]);

    // Now remove case 2.
    fs::write(
        skill_dir.join("evals/evals.json"),
        r#"{"skill_name":"test-skill","evals":[{"id":1,"prompt":"test","expected_output":"test","files":[],"assertions":[]}]}"#,
    )
    .expect("evals.json");
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-m", "remove case 2"]);

    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    assert_eq!(parsed["status"].as_str().expect("status"), "inconclusive");
    let transitions = parsed["transitions"].as_array().expect("transitions");
    let missing_in_head = transitions.iter().any(|t| {
        t["verdict"].as_str() == Some("missing_in_head") && t["case_id"].as_i64() == Some(2)
    });
    assert!(
        missing_in_head,
        "case 2 should be reported as missing_in_head: {stdout}"
    );
}

#[test]
fn compare_detects_skill_removed_in_head() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    // Remove the skill entirely.
    fs::remove_dir_all(root.join(".agents/skills/test-skill")).expect("remove skill");
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-m", "remove skill"]);

    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    assert_eq!(parsed["status"].as_str().expect("status"), "inconclusive");
    let reasons = parsed["inconclusive_reasons"].as_array().expect("reasons");
    let skill_missing = reasons
        .iter()
        .any(|r| r.as_str().unwrap_or_default().contains("test-skill"));
    assert!(skill_missing, "skill removal should be reported: {stdout}");
}

#[test]
fn compare_does_not_touch_working_tree() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    // Make a dirty change to the working tree.
    let dirty_file = root.join("dirty.txt");
    fs::write(&dirty_file, "uncommitted change").expect("dirty file");

    let (code, _stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");

    // The dirty file must still be there, unmodified.
    assert!(dirty_file.exists(), "working tree file was removed");
    let content = fs::read_to_string(&dirty_file).expect("read dirty file");
    assert_eq!(
        content, "uncommitted change",
        "working tree file was modified"
    );
}

#[test]
fn compare_cleans_up_snapshots() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    // Give the harness its own temp directory so cleanup can be checked
    // without scanning the shared system temp directory.
    let scratch = temp.path().join("scratch");
    fs::create_dir_all(&scratch).expect("scratch dir");

    let (code, _stdout, stderr) = run_cmd(
        harness(&root)
            .env("TMPDIR", &scratch)
            .env("TEMP", &scratch)
            .env("TMP", &scratch)
            .args([
                "eval",
                "--compare-revisions",
                "--compare-base",
                "HEAD",
                "--compare-head",
                "HEAD",
                "--format",
                "json",
            ]),
    );
    assert_eq!(code, Some(0), "{stderr}");

    // No leftover snapshot directories from this run.
    let leftovers: Vec<_> = fs::read_dir(&scratch)
        .expect("scratch dir")
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("do-harness-eval-compare-"))
        })
        .collect();
    assert!(
        leftovers.is_empty(),
        "snapshot directories were not cleaned up: {leftovers:?}"
    );
}

#[test]
fn compare_conflicts_with_bless() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    let (code, _stdout, _stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD",
        "--bless",
    ]));
    assert_eq!(code, Some(2), "compare+bless must be rejected");
}
