//! Acceptance fixtures for `do-harness migrate` and the doctor schema check.
//!
//! Migration edits the policy file, so every refusal is proven to leave the
//! bytes untouched, and the applied result is reloaded by the real config
//! parser rather than asserted as text alone.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use serde_json::Value;

mod support;

use support::{harness, run};

const V0_CONFIG: &str = r#"
language = "generic"

[[sensors]]
name = "check"
argv = ["true"]
allow_failure = true
"#;

fn fixture(config: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::write(root.join("do-harness.toml"), config).unwrap();
    (dir, root)
}

fn read_config(root: &Path) -> String {
    std::fs::read_to_string(root.join("do-harness.toml")).unwrap()
}

#[test]
fn diff_previews_without_writing() {
    let (_dir, root) = fixture(V0_CONFIG);
    let before = read_config(&root);
    let (code, stdout, stderr) =
        run(harness(&root).args(["migrate", "--diff", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let plan: Value = serde_json::from_str(&stdout).expect("plan json");
    assert_eq!(plan["from"], serde_json::json!(0));
    assert_eq!(plan["to"], serde_json::json!(1));
    assert_eq!(plan["applicable"], serde_json::json!(true));
    let reasons: Vec<&str> = plan["changes"]
        .as_array()
        .expect("changes")
        .iter()
        .map(|change| change["reason"].as_str().expect("reason"))
        .collect();
    assert!(reasons.contains(&"schema-version"), "{reasons:?}");
    assert!(reasons.contains(&"allow-failure-alias"), "{reasons:?}");
    assert_eq!(read_config(&root), before, "diff must not write");
}

#[test]
fn write_applies_a_config_the_parser_accepts() {
    let (_dir, root) = fixture(V0_CONFIG);
    let (code, stdout, stderr) = run(harness(&root).args(["migrate", "--write"]));
    assert_eq!(code, Some(0), "{stderr}\n{stdout}");
    let config = read_config(&root);
    assert!(config.contains("schema-version = 1"), "{config}");
    assert!(config.contains("severity = \"warn\""), "{config}");
    assert!(!config.contains("allow_failure"), "{config}");

    // Reloaded by the real parser, not just string-matched.
    let (code, stdout, stderr) = run(harness(&root).args(["list", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let names: Value = serde_json::from_str(&stdout).expect("list json");
    assert_eq!(names, serde_json::json!(["check"]));
}

#[test]
fn a_conflict_refuses_to_write() {
    let config = r#"
language = "generic"

[[sensors]]
name = "check"
argv = ["true"]
severity = "error"
allow_failure = true
"#;
    let (_dir, root) = fixture(config);
    let before = read_config(&root);
    let (code, _stdout, stderr) = run(harness(&root).args(["migrate", "--write"]));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("both `allow_failure` and `severity`"),
        "{stderr}"
    );
    assert_eq!(read_config(&root), before);
}

#[test]
fn a_newer_schema_is_refused() {
    let (_dir, root) = fixture("schema-version = 99\nlanguage = \"generic\"\n");
    let before = read_config(&root);
    let (code, _stdout, stderr) = run(harness(&root).args(["migrate", "--write"]));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("upgrade do-harness"), "{stderr}");
    assert_eq!(read_config(&root), before);
}

#[test]
fn a_current_file_is_a_noop() {
    let (_dir, root) = fixture("schema-version = 1\nlanguage = \"generic\"\n");
    let (code, stdout, _stderr) = run(harness(&root).args(["migrate", "--write"]));
    assert_eq!(code, Some(0));
    assert!(stdout.contains("already at schema version 1"), "{stdout}");
}

#[test]
fn diff_of_a_current_file_prints_an_empty_diff() {
    let (_dir, root) = fixture("schema-version = 1\nlanguage = \"generic\"\n");

    for args in [vec!["migrate", "--diff"], vec!["migrate"]] {
        let (code, stdout, stderr) = run(harness(&root).args(args.clone()));
        assert_eq!(code, Some(0), "{stderr}");
        assert!(
            !stdout.contains("already at schema version"),
            "the success prose belongs to --write; `{args:?}` printed: {stdout}"
        );
        assert!(
            stdout.contains("schema version 1 -> 1 (planned, 0 change(s))"),
            "`{args:?}` must preview an empty diff: {stdout}"
        );
    }
}

#[test]
fn diff_json_of_a_current_file_reports_zero_changes() {
    let (_dir, root) = fixture("schema-version = 1\nlanguage = \"generic\"\n");
    let (code, stdout, stderr) = run(harness(&root).args(["migrate", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("migrate json");
    assert_eq!(report["schema_version"], serde_json::json!(1));
    assert_eq!(report["applied"], serde_json::json!(false));
    assert_eq!(report["changes"], serde_json::json!([]));
    assert_eq!(report["conflicts"], serde_json::json!([]));
    assert_eq!(report["from"], serde_json::json!(1));
    assert_eq!(report["to"], serde_json::json!(1));

    // `--write` on a current file changes nothing, so it is not an application
    // either: the document stays machine-readable rather than turning to prose.
    let (code, stdout, stderr) =
        run(harness(&root).args(["migrate", "--write", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("migrate json");
    assert_eq!(report["applied"], serde_json::json!(false));
    assert_eq!(report["changes"], serde_json::json!([]));
}

#[test]
fn write_json_marks_the_plan_applied() {
    let (_dir, root) = fixture(V0_CONFIG);
    let (code, stdout, stderr) =
        run(harness(&root).args(["migrate", "--write", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("migrate json");
    assert_eq!(report["applied"], serde_json::json!(true));
    assert_eq!(report["schema_version"], serde_json::json!(0));
    assert!(
        !report["changes"].as_array().expect("changes").is_empty(),
        "the applied plan names its changes: {report}"
    );
    assert!(read_config(&root).contains("schema-version = 1"));
}

#[test]
fn a_missing_config_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    let (code, _stdout, stderr) = run(harness(dir.path()).args(["migrate", "--diff"]));
    assert_eq!(code, Some(2));
    assert!(stderr.contains("no "), "{stderr}");
    assert!(stderr.contains("do-harness.toml"), "{stderr}");
}

#[test]
fn doctor_recommends_migrate_and_accepts_the_result() {
    // A *declared* older version is skew; an absent key is a legacy file the
    // binary still reads, so `migrate --diff` is the recommendation there.
    let (_dir, root) = fixture(&format!("schema-version = 0\n{V0_CONFIG}"));
    support::git(&root, &["init", "-q"]);
    let (code, _stdout, stderr) = run(harness(&root).arg("doctor"));
    assert_eq!(code, Some(1), "an outdated schema is a doctor failure");
    assert!(
        stderr.contains("schema version 0 is outdated; run: do-harness migrate --write"),
        "{stderr}"
    );

    let (code, _stdout, stderr) = run(harness(&root).args(["migrate", "--write"]));
    assert_eq!(code, Some(0), "{stderr}");
    let (_code, stdout, stderr) = run(harness(&root).arg("doctor"));
    // The migrated workspace may still have unrelated failures (no hooks
    // installed in the fixture), but schema skew must be gone.
    assert!(
        !stdout.contains("schema version 0 is outdated")
            && !stderr.contains("schema version 0 is outdated"),
        "doctor still reports the old schema:\n{stdout}\n{stderr}"
    );
}

/// A layout this binary has no schema for: a top-level `[harness]` table, the
/// `signal_sets`/`workspace_dependencies` keys, and `[sensors.<name>]` tables
/// instead of `[[sensors]]` (#971).
const LEGACY_LAYOUT_CONFIG: &str = r#"
[harness]
language = "generic"
signal_sets = { feedback = ["check"] }
workspace_dependencies = ["crates/core"]

[sensors.check]
argv = ["true"]
"#;

#[test]
fn a_legacy_layout_is_not_reported_applicable() {
    let (_dir, root) = fixture(LEGACY_LAYOUT_CONFIG);
    let before = read_config(&root);
    let (code, stdout, stderr) =
        run(harness(&root).args(["migrate", "--diff", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}");
    let plan: Value = serde_json::from_str(&stdout).expect("plan json");
    assert_eq!(
        plan["applicable"],
        serde_json::json!(false),
        "a preview may not promise a write the parser rejects: {plan}"
    );
    let conflicts = plan["conflicts"].as_array().expect("conflicts");
    assert!(!conflicts.is_empty(), "{plan}");
    assert!(
        conflicts[0]
            .as_str()
            .expect("conflict")
            .contains("unknown field `harness`"),
        "{plan}"
    );
    assert_eq!(read_config(&root), before, "diff must not write");
}

#[test]
fn a_legacy_layout_refuses_write_and_keeps_the_bytes() {
    let (_dir, root) = fixture(LEGACY_LAYOUT_CONFIG);
    let before = read_config(&root);
    let (code, _stdout, stderr) = run(harness(&root).args(["migrate", "--write"]));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("cannot migrate mechanically"), "{stderr}");
    assert!(stderr.contains("unknown field `harness`"), "{stderr}");
    assert_eq!(read_config(&root), before);
}

#[test]
fn a_config_error_names_the_migration_command() {
    let (_dir, root) = fixture(LEGACY_LAYOUT_CONFIG);
    let (code, _stdout, stderr) = run(harness(&root).args(["list", "--format", "json"]));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("unknown field `harness`"), "{stderr}");
    assert!(
        stderr.contains("do-harness migrate --diff"),
        "a bare parse error reads as a typo: {stderr}"
    );
}
