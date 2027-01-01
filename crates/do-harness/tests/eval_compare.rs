//! Tests for `do-harness eval compare` revision comparison (#884, #895).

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

fn commit(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", message]);
}

/// Writes a `SKILL.md` whose body is `body`.
fn write_skill_md(dir: &Path, name: &str, body: &str) {
    fs::create_dir_all(dir).expect("skill dir");
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Test skill\n---\n\n{body}\n"),
    )
    .expect("SKILL.md");
}

/// Writes a walkthrough that turns the guidance under test into residue, so a
/// case's verdict depends on what the subject revision actually says.
fn write_guidance_walkthrough(skill_dir: &Path, name: &str) {
    let evals = skill_dir.join("evals");
    fs::create_dir_all(&evals).expect("evals dir");
    let script = evals.join("walkthrough.sh");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nset -e\n\
             skill=\"$DO_HARNESS_ROOT/.agents/skills/{name}/SKILL.md\"\n\
             mkdir -p \"$DO_HARNESS_ROOT/generated\"\n\
             if grep -q alpha \"$skill\"; then echo alpha > \"$DO_HARNESS_ROOT/generated/alpha.txt\"; fi\n\
             if grep -q beta \"$skill\"; then echo beta > \"$DO_HARNESS_ROOT/generated/beta.txt\"; fi\n\
             exit 0\n"
        ),
    )
    .expect("walkthrough.sh");
    make_executable(&script);
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) {}

/// A two-case fixture whose cases follow the `alpha` and `beta` guidance.
const GUIDANCE_EVALS: &str = r#"{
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

/// Creates a git repository with an initial commit containing a nested
/// tooling skill whose single case is measured by its walkthrough status.
fn setup_repo_with_skill(root: &Path, skill_name: &str, case_id: i64) {
    fs::create_dir_all(root.join(".agents/skills")).expect("skills root");
    let skill_dir = root.join(".agents/skills").join(skill_name);
    fs::create_dir_all(skill_dir.join("evals")).expect("evals dir");
    write_skill_md(&skill_dir, skill_name, "# Body alpha");
    fs::write(
        skill_dir.join("evals/evals.json"),
        format!(
            r#"{{"skill_name":"{skill_name}","evals":[{{"id":{case_id},"prompt":"test","expected_output":"test","files":[],"assertions":["walk:ok"]}}]}}"#
        ),
    )
    .expect("evals.json");

    git(root, &["init"]);
    commit(root, "initial");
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
fn compare_same_revision_reports_no_regressions() {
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
    assert_eq!(parsed["schema"].as_u64().expect("schema"), 2);
    assert_eq!(parsed["status"].as_str().expect("status"), "compared");
    assert_eq!(
        parsed["executor"].as_str().expect("executor"),
        "deterministic"
    );
    assert_eq!(parsed["arm"].as_str().expect("arm"), "with_skill");
    let skill = &parsed["skills"][0];
    assert_eq!(skill["regressions"].as_u64().expect("regressions"), 0);
    assert_eq!(skill["improvements"].as_u64().expect("improvements"), 0);
    assert!(
        skill["frozen_case_set"].as_bool().expect("frozen"),
        "the same revision must run one frozen case set: {stdout}"
    );
    for transition in parsed["transitions"].as_array().expect("transitions") {
        assert_eq!(
            transition["verdict"].as_str().expect("verdict"),
            "unchanged_pass",
            "a measured case must carry its verdict: {stdout}"
        );
        assert_eq!(transition["base_passed"].as_bool(), Some(true));
        assert_eq!(transition["head_passed"].as_bool(), Some(true));
    }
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
        r#"{"skill_name":"test-skill","evals":[{"id":1,"prompt":"test","expected_output":"test","files":[],"assertions":["walk:ok"]},{"id":2,"prompt":"new","expected_output":"new","files":[],"assertions":["walk:ok"]}]}"#,
    )
    .expect("evals.json");
    commit(&root, "add case 2");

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
    assert_eq!(
        parsed["skills"][0]["frozen_case_set"].as_bool(),
        Some(false),
        "a changed case set is not frozen: {stdout}"
    );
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
        r#"{"skill_name":"test-skill","evals":[{"id":1,"prompt":"test","expected_output":"test","files":[],"assertions":["walk:ok"]},{"id":2,"prompt":"new","expected_output":"new","files":[],"assertions":["walk:ok"]}]}"#,
    )
    .expect("evals.json");
    commit(&root, "add case 2");

    // Now remove case 2.
    fs::write(
        skill_dir.join("evals/evals.json"),
        r#"{"skill_name":"test-skill","evals":[{"id":1,"prompt":"test","expected_output":"test","files":[],"assertions":["walk:ok"]}]}"#,
    )
    .expect("evals.json");
    commit(&root, "remove case 2");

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
    commit(&root, "remove skill");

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

/// A mixed repository where equal aggregate scores hide a regression: the
/// product skill loses case 1 and gains case 2, so both revisions score 1/2.
#[test]
fn mixed_repository_equal_aggregate_scores_report_a_regression() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");

    // The product skill lives at the repository root.
    write_skill_md(&root, "product", "# Body alpha");
    fs::create_dir_all(root.join("evals")).expect("evals dir");
    fs::write(root.join("evals/evals.json"), GUIDANCE_EVALS).expect("evals.json");
    write_guidance_walkthrough(&root, "product");
    // A product file that must never travel as a skill asset.
    fs::create_dir_all(root.join("product")).expect("product dir");
    fs::write(root.join("product/handler.txt"), "product code\n").expect("handler");

    // Tooling skills under .agents/skills, one of which fails loudly if graded.
    let tooling = root.join(".agents/skills/tooling");
    fs::create_dir_all(tooling.join("evals")).expect("tooling evals");
    write_skill_md(&tooling, "tooling", "# Tooling");
    fs::write(
        tooling.join("evals/evals.json"),
        r#"{"skill_name":"tooling","evals":[{"id":9,"prompt":"t","expected_output":"t","files":[],"assertions":["exists:never-produced.txt"]}]}"#,
    )
    .expect("tooling evals.json");
    let failing = tooling.join("evals/walkthrough.sh");
    fs::write(&failing, "#!/bin/sh\nexit 7\n").expect("failing walkthrough");
    make_executable(&failing);

    git(&root, &["init"]);
    commit(&root, "base: product teaches alpha");

    // Head: the subject changes to beta and nothing else does.
    write_skill_md(&root, "product", "# Body beta");
    commit(&root, "head: product teaches beta");

    let (code, stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--root-skill",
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

    // Only the product skill is graded: the tooling fixture never ran.
    let skills = parsed["skills"].as_array().expect("skills");
    assert_eq!(
        skills.len(),
        1,
        "only the product skill is compared: {stdout}"
    );
    assert_eq!(skills[0]["name"].as_str(), Some("product"));
    assert_eq!(skills[0]["origin"].as_str(), Some("root"));
    assert_eq!(skills[0]["head_origin"].as_str(), Some("root"));
    assert_eq!(skills[0]["frozen_case_set"].as_bool(), Some(true));

    assert_eq!(
        skills[0]["regressions"].as_u64().expect("regressions"),
        1,
        "one case regressed: {stdout}"
    );
    assert_eq!(
        skills[0]["improvements"].as_u64().expect("improvements"),
        1,
        "one case improved, so the aggregate score is unchanged: {stdout}"
    );
    assert_eq!(parsed["status"].as_str().expect("status"), "compared");

    let transitions = parsed["transitions"].as_array().expect("transitions");
    let regression = transitions
        .iter()
        .find(|t| t["verdict"].as_str() == Some("regression"))
        .unwrap_or_else(|| panic!("no regression reported: {stdout}"));
    assert_eq!(regression["case_id"].as_i64(), Some(1));
    assert_eq!(regression["base_passed"].as_bool(), Some(true));
    assert_eq!(regression["head_passed"].as_bool(), Some(false));
    let improvement = transitions
        .iter()
        .find(|t| t["verdict"].as_str() == Some("improvement"))
        .unwrap_or_else(|| panic!("no improvement reported: {stdout}"));
    assert_eq!(improvement["case_id"].as_i64(), Some(2));

    // Baseline separation: a comparison runs no baseline and records nothing.
    assert!(
        !root.join(".do-harness/agent_state.db").exists(),
        "compare must not write run state or baselines"
    );
}

#[test]
fn compare_incompatible_eval_schema_is_actionable() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    // A field this binary does not know: a newer fixture contract.
    fs::write(
        root.join(".agents/skills/test-skill/evals/evals.json"),
        r#"{"skill_name":"test-skill","retry_policy":{"attempts":3},"evals":[{"id":1,"prompt":"test","expected_output":"test","files":[],"assertions":["walk:ok"]}]}"#,
    )
    .expect("evals.json");
    commit(&root, "incompatible fixture");

    let (code, _stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "an unreadable fixture must be a non-success result: {stderr}"
    );
    assert!(stderr.contains("retry_policy"), "{stderr}");
    assert!(stderr.contains("test-skill"), "{stderr}");
}

#[test]
fn compare_ambiguous_skill_identity_is_actionable() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "first", 1);
    // A second tooling skill claiming the same frontmatter name.
    let second = root.join(".agents/skills/second");
    fs::create_dir_all(second.join("evals")).expect("second evals");
    write_skill_md(&second, "first", "# Body alpha");
    fs::copy(
        root.join(".agents/skills/first/evals/evals.json"),
        second.join("evals/evals.json"),
    )
    .expect("copy evals");
    commit(&root, "ambiguous identity");

    let (code, _stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "an ambiguous identity must be a non-success result: {stderr}"
    );
    assert!(stderr.contains("collision"), "{stderr}");
}

#[test]
fn compare_without_root_skill_is_actionable() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("repo");
    setup_repo_with_skill(&root, "test-skill", 1);

    let (code, _stdout, stderr) = run_cmd(harness(&root).args([
        "eval",
        "--root-skill-only",
        "--compare-revisions",
        "--compare-base",
        "HEAD",
        "--compare-head",
        "HEAD",
        "--format",
        "json",
    ]));
    assert_eq!(
        code,
        Some(2),
        "a requested root selection without SKILL.md must fail: {stderr}"
    );
    assert!(stderr.contains("SKILL.md"), "{stderr}");
}

#[path = "eval_compare/frozen.rs"]
mod frozen;
#[path = "eval_compare/replay.rs"]
mod replay;
