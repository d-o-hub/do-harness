//! Acceptance tests for `[[sensors]] plugin` resolution (#575).
//!
//! A plugin sensor must be indistinguishable from an inline sensor once the
//! config is loaded: `list` shows it, `verify` runs the manifest's command
//! line under the same execution contract, and an unresolvable reference
//! fails closed instead of silently skipping the sensor.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use serde_json::Value;

mod support;

use support::{git, harness, run};

/// Creates a committed git repo with the given config text.
fn fixture(config: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::write(root.join("do-harness.toml"), config).unwrap();
    std::fs::write(root.join("lib.rs"), "v1\n").unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "test: base"]);
    (dir, root)
}

/// Writes a plugin manifest named `ruff` running the given command.
fn write_plugin(root: &Path, argv: &str) {
    let dir = root.join("sensor-plugins");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("ruff.toml"),
        format!("schema-version = 1\nname = \"ruff\"\nargv = [{argv}]\n"),
    )
    .unwrap();
}

#[test]
fn a_plugin_sensor_lists_and_verifies_like_an_inline_sensor() {
    let config = r#"
language = "generic"

[[sensors]]
name = "lint"
plugin = "ruff"
"#;
    let (dir, root) = fixture(config);
    write_plugin(
        &root,
        "\"bash\", \"-c\", \"echo plugin-sensor-ran; exit 0\"",
    );
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "test: plugin"]);

    let (code, stdout, stderr) = run(harness(&root).args(["list", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}\n{stdout}");
    let names: Value = serde_json::from_str(&stdout).expect("list json");
    assert_eq!(names, serde_json::json!(["lint"]));

    let (code, stdout, stderr) = run(harness(&root).args(["verify", "--format", "json"]));
    assert_eq!(code, Some(0), "{stderr}\n{stdout}");
    let report: Value = serde_json::from_str(&stdout).expect("verify json");
    assert_eq!(report["ok"], serde_json::json!(true), "{report}");
    assert_eq!(report["sensors"][0]["exit_code"], serde_json::json!(0));
    assert_eq!(report["sensors"][0]["execution"], serde_json::json!("ran"));
    drop(dir);
}

#[test]
fn a_failing_plugin_sensor_fails_the_gate() {
    let config = r#"
language = "generic"

[[sensors]]
name = "lint"
plugin = "ruff"
"#;
    let (dir, root) = fixture(config);
    write_plugin(
        &root,
        "\"bash\", \"-c\", \"echo plugin-sensor-failed; exit 3\"",
    );
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "test: plugin"]);

    let (code, stdout, stderr) = run(harness(&root).args(["verify"]));
    assert_ne!(code, Some(0), "{stderr}\n{stdout}");
    assert!(stderr.contains("plugin-sensor-failed"), "{stderr}");
    drop(dir);
}

#[test]
fn an_unknown_plugin_reference_fails_closed() {
    let config = r#"
language = "generic"

[[sensors]]
name = "lint"
plugin = "missing"
"#;
    let (dir, root) = fixture(config);
    let (code, _stdout, stderr) = run(harness(&root).args(["verify"]));
    assert_ne!(code, Some(0), "{stderr}");
    assert!(
        stderr.contains("unknown sensor plugin 'missing'"),
        "{stderr}"
    );
    drop(dir);
}

#[test]
fn a_malformed_manifest_fails_closed() {
    let config = r#"
language = "generic"

[[sensors]]
name = "lint"
plugin = "ruff"
"#;
    let (dir, root) = fixture(config);
    let plugins = root.join("sensor-plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("ruff.toml"), "name = \"ruff\"\n").unwrap();
    let (code, _stdout, stderr) = run(harness(&root).args(["verify"]));
    assert_ne!(code, Some(0), "{stderr}");
    assert!(stderr.contains("sensor-plugins"), "{stderr}");
    drop(dir);
}
