//! Real CLI coverage for event-triggered selective revalidation reports.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;
use std::path::{Path, PathBuf};

mod support;

use support::{git, harness, run};

fn repo(with_mapping: bool) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::create_dir(root.join("plans")).unwrap();
    std::fs::write(
        root.join("plans/contract.md"),
        "# Reject invalid attempts\n",
    )
    .unwrap();
    if with_mapping {
        std::fs::write(
            root.join("plans/verification-scenarios.json"),
            r#"{
        "schema_version":1,"signal_set":"verification",
        "requirements":[{"id":"task.validate","source":"plans/contract.md","scenarios":[{
            "id":"task.invalid","expected":"reject","sensor":"contract","test_id":"task::reject"}]}]}"#,
        )
        .unwrap();
    }
    std::fs::write(
        root.join("do-harness.toml"),
        r#"
        language = "generic"
        [signal-sets]
        verification = ["contract"]
        [[sensors]]
        name = "contract"
        argv = ["true"]
        when-changed = ["src/**/*.rs"]
    "#,
    )
    .unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "test: revalidate contract"]);
    (dir, root)
}

fn revalidate(root: &Path) -> Value {
    let (code, out, err) = run(harness(root).args([
        "revalidate",
        "--set",
        "verification",
        "--changed",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{out}\n{err}");
    serde_json::from_str(&out).unwrap()
}

#[test]
fn an_implementation_change_selects_the_mapped_scenario_and_its_sensor() {
    let (_dir, root) = repo(true);
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "fn main() {}\n").unwrap();
    let report = revalidate(&root);
    assert_eq!(report["scenario_mapping"], "present");
    assert_eq!(report["scope"], "selective");
    assert_eq!(report["changed_files"][0], "src/lib.rs");
    let scenario = &report["affected_scenarios"][0];
    assert_eq!(scenario["scenario"], "task.invalid");
    assert_eq!(scenario["requirement"], "task.validate");
    assert_eq!(scenario["sensor"], "contract");
    assert_eq!(scenario["reason"], "sensor-input-changed");
    assert_eq!(report["selected"][0]["name"], "contract");
    assert_eq!(report["skipped"], serde_json::json!([]));
    assert_eq!(
        report["next_checks"][0],
        "verify --set verification --changed"
    );
    assert_eq!(report["advisory"], true);
}

#[test]
fn a_spec_change_is_attributed_to_the_requirement_source() {
    let (_dir, root) = repo(true);
    std::fs::write(
        root.join("plans/contract.md"),
        "# Reject incompatible attempts\n",
    )
    .unwrap();
    let report = revalidate(&root);
    assert_eq!(report["scope"], "selective");
    assert_eq!(
        report["affected_scenarios"][0]["reason"],
        "requirement-source-changed"
    );
}

#[test]
fn a_mapping_change_invalidates_every_mapped_scenario() {
    let (_dir, root) = repo(true);
    std::fs::write(
        root.join("plans/verification-scenarios.json"),
        r#"{
        "schema_version":1,"signal_set":"verification",
        "requirements":[{"id":"task.validate","source":"plans/contract.md","scenarios":[{
            "id":"task.invalid","expected":"reject","sensor":"contract","test_id":"task::reject"}]}]}
"#,
    )
    .unwrap();
    let report = revalidate(&root);
    assert_eq!(report["scope"], "selective");
    assert_eq!(report["affected_scenarios"][0]["reason"], "mapping-changed");
}

#[test]
fn an_unaccounted_change_requires_the_full_configured_set() {
    let (_dir, root) = repo(true);
    std::fs::write(root.join("README.md"), "# unrelated\n").unwrap();
    let report = revalidate(&root);
    assert_eq!(report["scope"], "full");
    let reasons = report["full_scope_reasons"].as_array().unwrap();
    assert_eq!(reasons.len(), 1);
    assert!(
        reasons[0]
            .as_str()
            .unwrap()
            .contains("unaccounted change 'README.md'"),
        "{}",
        reasons[0]
    );
    assert_eq!(
        report["affected_scenarios"][0]["reason"],
        "full-verification-required"
    );
    assert_eq!(report["next_checks"][0], "verify --set verification");
}

#[test]
fn without_a_mapping_the_report_stays_at_sensor_granularity() {
    let (_dir, root) = repo(false);
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "fn main() {}\n").unwrap();
    let report = revalidate(&root);
    assert_eq!(report["scenario_mapping"], "absent");
    assert_eq!(report["scope"], "selective");
    assert_eq!(report["affected_scenarios"], serde_json::json!([]));
    assert_eq!(report["selected"][0]["name"], "contract");
    let unaccounted = {
        std::fs::create_dir(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/notes.md"), "notes\n").unwrap();
        revalidate(&root)
    };
    assert_eq!(unaccounted["scope"], "selective");
    assert_eq!(unaccounted["selected"][0]["name"], "contract");
}

#[test]
fn without_an_observed_change_the_whole_set_is_required() {
    let (_dir, root) = repo(true);
    let (code, out, err) =
        run(harness(&root).args(["revalidate", "--set", "verification", "--format", "json"]));
    assert_eq!(code, Some(0), "{out}\n{err}");
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["scope"], "full");
    assert_eq!(report["next_checks"][0], "verify --set verification");
}

#[test]
fn the_report_is_deterministic_for_the_same_observed_change() {
    let (_dir, root) = repo(true);
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "fn main() {}\n").unwrap();
    let first = revalidate(&root);
    let second = revalidate(&root);
    assert_eq!(first, second);
}

#[test]
fn failed_discovery_requires_the_full_configured_set() {
    let (_dir, root) = repo(true);
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "fn main() {}\n").unwrap();
    std::fs::remove_dir_all(root.join(".git")).unwrap();
    let report = revalidate(&root);
    assert_eq!(report["scope"], "full");
    assert!(
        report["full_scope_reasons"][0]
            .as_str()
            .unwrap()
            .contains("change discovery failed")
    );
    assert_eq!(
        report["affected_scenarios"][0]["reason"],
        "full-verification-required"
    );
    assert_eq!(report["next_checks"][0], "verify --set verification");
}

fn revalidate_input(root: &Path, event: &str) -> (Option<i32>, Value, String) {
    std::fs::write(root.join("event.json"), event).unwrap();
    let (code, out, err) = run(harness(root).args([
        "revalidate",
        "--set",
        "verification",
        "--input",
        "event.json",
        "--format",
        "json",
    ]));
    if code == Some(0) {
        (code, serde_json::from_str(&out).unwrap(), err)
    } else {
        (code, Value::Null, err)
    }
}

#[test]
fn an_external_event_reports_the_same_selective_scope_as_git_observation() {
    let (_dir, root) = repo(true);
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "fn main() {}\n").unwrap();
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "test: implementation"]);
    let (_code, report, _err) = revalidate_input(
        &root,
        r#"{"schema_version":1,"workspace_revision":"abc",
            "changed_paths":["src/lib.rs"],"changed_paths_complete":true}"#,
    );
    assert_eq!(report["selection_mode"], "external-input");
    assert_eq!(report["input_revision"], "abc");
    assert_eq!(report["scope"], "selective");
    assert_eq!(report["changed_files"][0], "src/lib.rs");
    let scenario = &report["affected_scenarios"][0];
    assert_eq!(scenario["scenario"], "task.invalid");
    assert_eq!(scenario["reason"], "sensor-input-changed");
    assert_eq!(report["next_checks"][0], "verify --set verification");
}

#[test]
fn an_incomplete_external_inventory_requires_full_verification() {
    let (_dir, root) = repo(true);
    let (_code, report, _err) = revalidate_input(
        &root,
        r#"{"schema_version":1,"changed_paths":["src/lib.rs"]}"#,
    );
    assert_eq!(report["scope"], "full");
    assert!(
        report["full_scope_reasons"][0]
            .as_str()
            .unwrap()
            .contains("change discovery failed")
    );
    assert!(
        report["discovery_error"]
            .as_str()
            .unwrap()
            .contains("inventory is incomplete")
    );
}

#[test]
fn an_unaccounted_external_path_requires_full_verification() {
    let (_dir, root) = repo(true);
    let (_code, report, _err) = revalidate_input(
        &root,
        r#"{"schema_version":1,
            "changed_paths":["vendor/blob.bin"],"changed_paths_complete":true}"#,
    );
    assert_eq!(report["scope"], "full");
    assert!(
        report["full_scope_reasons"][0]
            .as_str()
            .unwrap()
            .contains("unaccounted")
    );
}

#[test]
fn a_future_schema_external_input_fails_closed() {
    let (_dir, root) = repo(true);
    let (code, _report, err) = revalidate_input(&root, r#"{"schema_version":2}"#);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("schema version"), "{err}");
}

#[test]
fn a_glob_external_path_fails_closed() {
    let (_dir, root) = repo(true);
    let (code, _report, err) =
        revalidate_input(&root, r#"{"schema_version":1,"changed_paths":["src/**"]}"#);
    assert_eq!(code, Some(2), "{err}");
}

#[test]
fn an_external_input_conflicts_with_git_observation_flags() {
    let (_dir, root) = repo(true);
    std::fs::write(root.join("event.json"), r#"{"schema_version":1}"#).unwrap();
    let (code, _out, err) =
        run(harness(&root).args(["revalidate", "--input", "event.json", "--changed"]));
    assert_ne!(code, Some(0), "{err}");
}

/// Two sensors whose inputs do not overlap, so a selection is observable.
fn two_sensor_repo(with_mapping: bool) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::create_dir(root.join("plans")).unwrap();
    std::fs::write(
        root.join("plans/contract.md"),
        "# Reject invalid attempts\n",
    )
    .unwrap();
    if with_mapping {
        std::fs::write(
            root.join("plans/verification-scenarios.json"),
            r#"{
        "schema_version":1,"signal_set":"verification",
        "requirements":[{"id":"task.validate","source":"plans/contract.md","scenarios":[{
            "id":"task.invalid","expected":"reject","sensor":"api","test_id":"task::reject"}]}]}"#,
        )
        .unwrap();
    }
    std::fs::write(
        root.join("do-harness.toml"),
        r#"
        language = "generic"
        [signal-sets]
        verification = ["api", "web"]
        [[sensors]]
        name = "api"
        argv = ["true"]
        when-changed = ["src/api/**"]
        [[sensors]]
        name = "web"
        argv = ["true"]
        when-changed = ["src/web/**"]
    "#,
    )
    .unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "test: two sensors"]);
    (dir, root)
}

fn plan_sensor_names(root: &Path, extra: &[&str]) -> Vec<String> {
    let mut args = vec![
        "verify",
        "--set",
        "verification",
        "--simulate",
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    let (code, out, err) = run(harness(root).args(args));
    assert_eq!(code, Some(0), "simulate must exit 0:\n{out}\n{err}");
    let plan: Value = serde_json::from_str(&out).expect("plan json");
    plan["estimated_order"]
        .as_array()
        .expect("estimated_order")
        .iter()
        .map(|name| name.as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_range_and_working_tree_union_keeps_both_git_flags() {
    let (_dir, root) = two_sensor_repo(false);
    git(&root, &["tag", "base"]);
    std::fs::create_dir_all(root.join("src/api")).unwrap();
    std::fs::write(root.join("src/api/lib.rs"), "pub fn api() {}\n").unwrap();
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "feat: api change"]);
    std::fs::create_dir_all(root.join("src/web")).unwrap();
    std::fs::write(root.join("src/web/lib.rs"), "pub fn web() {}\n").unwrap();

    let (code, out, err) = run(harness(&root).args([
        "revalidate",
        "--set",
        "verification",
        "--since",
        "base",
        "--changed",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{out}\n{err}");
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["selection_mode"], "working-tree+range");
    assert_eq!(
        report["next_checks"][0], "verify --set verification --since base --changed",
        "a union selection needs both flags: --since alone drops the working tree and \
         --changed alone drops the committed range"
    );

    // The emitted command must select what the report lists (issue #727).
    let names = plan_sensor_names(&root, &["--since", "base", "--changed"]);
    assert!(names.contains(&"api".to_owned()), "{names:?}");
    assert!(names.contains(&"web".to_owned()), "{names:?}");
}

#[test]
fn each_single_selection_mode_keeps_exactly_its_own_flag() {
    let (_dir, root) = two_sensor_repo(false);
    git(&root, &["tag", "base"]);
    std::fs::create_dir_all(root.join("src/api")).unwrap();
    std::fs::write(root.join("src/api/lib.rs"), "pub fn api() {}\n").unwrap();
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "feat: api change"]);

    let (code, out, _) = run(harness(&root).args([
        "revalidate",
        "--set",
        "verification",
        "--since",
        "base",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0));
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["selection_mode"], "range");
    assert_eq!(
        report["next_checks"][0],
        "verify --set verification --since base"
    );

    let (_dir, root) = two_sensor_repo(false);
    std::fs::create_dir_all(root.join("src/web")).unwrap();
    std::fs::write(root.join("src/web/lib.rs"), "pub fn web() {}\n").unwrap();
    let (code, out, _) = run(harness(&root).args([
        "revalidate",
        "--set",
        "verification",
        "--changed",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0));
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["selection_mode"], "working-tree");
    assert_eq!(
        report["next_checks"][0],
        "verify --set verification --changed"
    );
}

#[test]
fn a_full_fallback_requires_every_candidate_and_skips_none() {
    let (_dir, root) = two_sensor_repo(true);
    // An unmapped file plus a working-tree change the mapping does not cover:
    // the change set outruns the declared inputs, so the whole set is required.
    std::fs::write(root.join("notes.md"), "unmapped\n").unwrap();
    std::fs::create_dir_all(root.join("src/web")).unwrap();
    std::fs::write(root.join("src/web/lib.rs"), "pub fn web() {}\n").unwrap();

    let report = revalidate(&root);
    assert_eq!(report["scope"], "full");
    assert!(
        !report["full_scope_reasons"]
            .as_array()
            .expect("reasons")
            .is_empty(),
        "{report}"
    );
    assert_eq!(
        report["skipped"],
        serde_json::json!([]),
        "a full fallback skips nothing"
    );
    let required: Vec<&str> = report["selected"]
        .as_array()
        .expect("selected")
        .iter()
        .map(|selected| selected["name"].as_str().unwrap())
        .collect();
    assert_eq!(required, vec!["api", "web"], "{report}");
    assert_eq!(
        report["selected"][0]["reason"],
        "full-verification-required"
    );
    assert_eq!(report["next_checks"][0], "verify --set verification");

    // The unfiltered dry run and the required list agree.
    let names = plan_sensor_names(&root, &[]);
    assert_eq!(
        names, required,
        "the command and the list describe one plan"
    );
}
