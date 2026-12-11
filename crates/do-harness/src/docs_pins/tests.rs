//! Unit table for `docs pins` (#684), replacing the ported script's
//! `--self-test`.
//!
//! Both directions matter: a matching pin must pass, and a stale one must fail.
//! A check that can only pass is decoration.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use super::{PinsError, check, install_pin};

/// Writes a workspace whose only document pins `pin`.
fn workspace(dir: &Path, version: &str, pin: &str) {
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!("[workspace.package]\nversion = \"{version}\"\n"),
    )
    .unwrap();
    std::fs::write(
        dir.join("docs/contracts.toml"),
        "version = 1\n\n[pins]\nfiles = [\"README.md\"]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("README.md"),
        format!(
            "# Guide\n\ncurl -fsSL https://example.invalid/install.sh | sh -s -- --version {pin}\n"
        ),
    )
    .unwrap();
}

#[test]
fn a_matching_pin_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "1.2.3", "v1.2.3");
    let report = check(dir.path(), None).expect("a matching pin is not a finding");
    assert_eq!(report.version, "1.2.3");
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}

#[test]
fn a_stale_pin_names_the_document_and_line() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "1.2.3", "v0.9.0");
    let report = check(dir.path(), None).expect("a stale pin is a report, not a usage error");
    assert_eq!(report.findings_count, 1);
    let finding = &report.findings[0];
    assert_eq!(finding.path, "README.md");
    assert_eq!(finding.line, 3);
    assert_eq!(finding.pin, "v0.9.0");
}

#[test]
fn a_policy_without_pins_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "1.2.3", "v1.2.3");
    std::fs::write(dir.path().join("docs/contracts.toml"), "version = 1\n").unwrap();
    let err = check(dir.path(), None).expect_err("a policy that pins nothing cannot pass");
    assert!(
        matches!(err, PinsError::Usage(ref message) if message.contains("[pins]")),
        "{err}"
    );
}

#[test]
fn a_missing_workspace_version_is_a_violation() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "1.2.3", "v1.2.3");
    std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    let err = check(dir.path(), None).expect_err("no workspace version, no check");
    assert!(matches!(err, PinsError::Violation(_)), "{err}");
}

#[test]
fn a_declared_document_that_is_absent_is_not_a_claim() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "1.2.3", "v1.2.3");
    std::fs::write(
        dir.path().join("docs/contracts.toml"),
        "version = 1\n\n[pins]\nfiles = [\"README.md\", \"docs/adoption.md\"]\n",
    )
    .unwrap();
    let report = check(dir.path(), None).expect("one readable document is enough");
    assert_eq!(report.findings, Vec::new());
}

#[test]
fn every_declared_document_being_absent_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "1.2.3", "v1.2.3");
    std::fs::remove_file(dir.path().join("README.md")).unwrap();
    let err = check(dir.path(), None).expect_err("nothing read is nothing proven");
    assert!(matches!(err, PinsError::Usage(_)), "{err}");
}

#[test]
fn only_install_snippets_state_a_pin() {
    // The historical example in docs/releasing.md and ordinary prose must not be
    // read as an install instruction.
    assert_eq!(
        install_pin("install.sh | sh -s -- --version v0.2.1"),
        Some("v0.2.1".to_owned())
    );
    assert_eq!(
        install_pin("the release v0.2.1 shipped this"),
        None,
        "a tag in prose is not an install pin"
    );
    assert_eq!(
        install_pin("--version v0.2.1-rc.1"),
        Some("v0.2.1".to_owned()),
        "the numeric part is the pin"
    );
    assert_eq!(install_pin("--version v"), None);
}
