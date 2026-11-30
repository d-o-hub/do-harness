//! End-to-end checks for the installed ruff sensor binary.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;

#[test]
fn manifest_flag_prints_a_valid_root_manifest() {
    let output = Command::new(env!("CARGO_BIN_EXE_do-harness-sensor-ruff"))
        .arg("--manifest")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let entries = do_harness_sensor::Manifest::parse(&stdout)
        .unwrap()
        .into_entries();
    assert_eq!(entries["python.ruff"].as_slice(), ["ruff", "check", "."]);
}

#[test]
fn invalid_args_fail_with_a_usage_message() {
    let output = Command::new(env!("CARGO_BIN_EXE_do-harness-sensor-ruff"))
        .arg("--bogus")
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage:"), "{stderr}");
}

#[test]
fn manifest_is_rejected_when_combined_with_other_args() {
    let output = Command::new(env!("CARGO_BIN_EXE_do-harness-sensor-ruff"))
        .args(["--manifest", "--bogus"])
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
}
