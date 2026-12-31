//! A proposed grader cannot supply evidence about a subject change.
use super::*;

fn product(root: &Path) {
    git(root, &["init"]);
    write_product(root);
}

fn write_product(root: &Path) {
    write_skill_md(root, "product", "# Body alpha");
    write_guidance_walkthrough(root, "product");
    fs::write(root.join("evals/evals.json"), GUIDANCE_EVALS).unwrap();
}

fn compare(root: &Path) -> serde_json::Value {
    let (code, stdout, stderr) = run_cmd(harness(root).args([
        "eval",
        "--root-skill",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

#[test]
fn proposed_grader_and_missing_pair_cannot_hide_a_loss() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    commit(root, "reviewed grader");
    write_skill_md(root, "product", "# Body beta");
    let mut suite: serde_json::Value = serde_json::from_str(GUIDANCE_EVALS).unwrap();
    suite["evals"][0]["assertions"][0] = "walk:ok".into();
    suite["evals"][1]["id"] = 3.into();
    fs::write(root.join("evals/evals.json"), suite.to_string()).unwrap();
    fs::write(
        root.join("evals/walkthrough.sh"),
        "#!/bin/sh\nmkdir -p generated\ntouch generated/alpha.txt\n",
    )
    .unwrap();
    commit(root, "weaken the assertion and replace a case");
    let report = compare(root);
    assert_eq!(report["status"], "inconclusive");
    assert_eq!(report["verdict"], "regression");
    let skill = &report["skills"][0];
    assert_ne!(skill["base_subject_sha256"], skill["head_subject_sha256"]);
    assert_ne!(
        skill["base_walkthrough_sha256"],
        skill["head_walkthrough_sha256"]
    );
    assert_eq!(skill["base_attempts"], 1);
    assert_eq!(skill["head_attempts"], 1);
    let cases = &report["transitions"];
    assert_eq!(cases[0]["verdict"], "regression");
    assert_eq!(cases[1]["verdict"], "missing_in_head");
    assert_eq!(cases[2]["verdict"], "missing_in_base");
    assert!(cases[2].get("head_passed").is_none());
}

#[test]
fn grader_only_without_trace_never_launches_either_walkthrough() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    let marker = root.join("unexpected");
    let script = root.join("evals/walkthrough.sh");
    let trap = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
    fs::write(&script, &trap).unwrap();
    commit(root, "old grader");
    fs::write(script, format!("{trap}exit 1\n")).unwrap();
    commit(root, "new grader");
    let report = compare(root);
    assert!(!marker.exists());
    assert_eq!(report["verdict"], "inconclusive");
    assert_eq!(report["skills"][0]["base_attempts"], 0);
    assert_eq!(report["skills"][0]["head_attempts"], 0);
    assert!(
        report["inconclusive_reasons"]
            .to_string()
            .contains("executor status and assertion inputs")
    );
}

#[test]
fn shared_failure_is_visible_without_blame() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    product(root);
    commit(root, "alpha only");
    write_skill_md(root, "product", "# Body still alpha");
    commit(root, "still alpha only");
    let report = compare(root);
    assert_eq!(report["verdict"], "unchanged_failure");
    assert_eq!(report["transitions"][1]["verdict"], "unchanged_failure");
}

#[test]
fn base_directory_alias_follows_the_logical_skill_across_rename() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let old = root.join(".agents/skills/old");
    write_product(&old);
    git(root, &["init"]);
    commit(root, "old directory");
    let new = root.join(".agents/skills/new");
    fs::rename(&old, &new).unwrap();
    write_skill_md(&new, "product", "# Body beta");
    write_skill_md(&old, "unrelated", "# Other");
    commit(root, "reuse the old alias");
    let (code, stdout, stderr) = run_cmd(harness(root).args([
        "eval",
        "--skill",
        "old",
        "--compare-revisions",
        "--compare-base",
        "HEAD~1",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["verdict"], "regression");
    assert_eq!(report["skills"][0]["name"], "product");
    assert_eq!(report["status"], "compared");
}

#[test]
fn zero_attempt_budget_is_rejected_before_snapshot_creation() {
    let temp = tempfile::tempdir().unwrap();
    let (code, _, stderr) = run_cmd(harness(temp.path()).args([
        "eval",
        "--compare-revisions",
        "--compare-base",
        "HEAD",
        "--trials",
        "0",
    ]));
    assert_eq!(code, Some(2));
    assert!(stderr.contains("one deterministic trial"), "{stderr}");
}
