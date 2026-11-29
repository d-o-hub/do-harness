//! Real CLI coverage for event-triggered selective revalidation reports.

#![allow(clippy::unwrap_used)]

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
