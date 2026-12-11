//! `generated-paths` and the intentional EMPTY (generated) verdict (#811).
//!
//! A change consisting solely of generated artifacts matches no sensor
//! `when-changed` set, so the run used to record plain VACUOUS — indistinguishable
//! from a coverage gap. With `generated-paths` declared in `do-harness.toml`,
//! the same run reports the distinct intentional verdict in the footer and the
//! JSON document while staying non-evidence (`vacuous` remains true).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;
use std::path::{Path, PathBuf};

mod support;

use support::{git, harness, run};

fn repo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("docs/standards")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "fn main() {}\n").unwrap();
    std::fs::write(
        root.join("docs/standards/w3c-status-2026.json"),
        "{\"status\": \"current\"}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("do-harness.toml"),
        r#"
        language = "generic"
        generated-paths = ["docs/standards/**"]
        [[sensors]]
        name = "rust"
        argv = ["true"]
        when-changed = ["src/**/*.rs"]
    "#,
    )
    .unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "test: generated-paths fixture"]);
    (dir, root)
}

fn verify_changed(root: &Path) -> (Option<i32>, String, String) {
    run(harness(root).args(["verify", "--changed", "--format", "json"]))
}

/// A docs-standards-only change selects no sensor and reports the intentional
/// verdict, not plain VACUOUS; the run still records as non-evidence.
#[test]
fn a_generated_only_change_reports_the_intentional_verdict() {
    let (_dir, root) = repo();
    std::fs::write(
        root.join("docs/standards/w3c-status-2026.json"),
        "{\"status\": \"drifted\"}\n",
    )
    .unwrap();

    let (code, out, err) = verify_changed(&root);
    assert_eq!(code, Some(0), "{out}\n{err}");
    assert!(
        err.contains("EMPTY (generated)"),
        "footer must name the intentional verdict: {out}\n{err}"
    );
    assert!(
        !err.contains("VACUOUS: no sensors selected"),
        "plain VACUOUS must not fire for a generated-only change: {out}\n{err}"
    );

    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["vacuous"], true, "the run is still not evidence");
    assert_eq!(report["empty_reason"], "generated");
    assert_eq!(report["ok"], true);
}

/// A change outside the generated globs is a coverage gap for a sensor-less
/// set — but here a sensor matches, so the run is neither vacuous nor empty.
#[test]
fn a_code_change_selects_its_sensor_and_omits_the_reason() {
    let (_dir, root) = repo();
    std::fs::write(root.join("src/lib.rs"), "fn changed() {}\n").unwrap();

    let (code, out, err) = verify_changed(&root);
    assert_eq!(code, Some(0), "{out}\n{err}");
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["vacuous"], serde_json::Value::Null);
    assert_eq!(report["empty_reason"], serde_json::Value::Null);
    assert_eq!(report["sensors"][0]["name"], "rust");
}

/// Without a `generated-paths` declaration the same generated-only change
/// stays plain VACUOUS: the verdict is opt-in configuration, fail-closed.
#[test]
fn without_generated_paths_the_run_stays_vacuous() {
    let (_dir, root) = repo();
    std::fs::write(
        root.join("do-harness.toml"),
        r#"
        language = "generic"
        [[sensors]]
        name = "rust"
        argv = ["true"]
        when-changed = ["src/**/*.rs"]
    "#,
    )
    .unwrap();
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "test: drop generated-paths"]);
    std::fs::write(
        root.join("docs/standards/w3c-status-2026.json"),
        "{\"status\": \"drifted\"}\n",
    )
    .unwrap();

    let (code, out, err) = verify_changed(&root);
    assert_eq!(code, Some(0), "{out}\n{err}");
    assert!(
        err.contains("VACUOUS: no sensors selected"),
        "undeclared generated paths must stay VACUOUS: {out}\n{err}"
    );
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["empty_reason"], serde_json::Value::Null);
}
