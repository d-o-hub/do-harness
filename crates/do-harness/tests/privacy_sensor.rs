//! Test suite for the native privacy sensor (`helpers privacy`).
//!
//! Verifies acceptance criteria:
//! - A template file containing a real-looking email fails with `file:line`.
//! - Fresh `do-harness init` output passes the privacy sensor.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use support::harness;

/// Runs the native sensor against `root`.
fn privacy(root: &std::path::Path) -> std::process::Output {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_do-harness"));
    support::clear_git_view(&mut cmd);
    cmd.arg("--root")
        .arg(root)
        .args(["helpers", "privacy"])
        .output()
        .expect("run helpers privacy")
}

#[test]
fn privacy_sensor_rejects_real_email_in_templates() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();

    // Create a fake templates structure
    let template_dir = root.join("crates/do-harness/templates");
    std::fs::create_dir_all(&template_dir).unwrap();

    let bad_template = template_dir.join("sample.txt");
    std::fs::write(&bad_template, "author: john.doe@realcompany.com\n").unwrap();

    let output = privacy(root);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !output.status.success(),
        "helpers privacy should fail when a real-looking email is present in templates. Output:\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
    );

    // Standardize path separators for Windows stdout matching
    let normalized_stdout = stdout.replace('\\', "/");

    assert!(
        normalized_stdout.contains("crates/do-harness/templates/sample.txt:1: real or non-example email address 'john.doe@realcompany.com' found"),
        "expected file:line error message in stdout, got:\n{stdout}"
    );
    assert!(
        stdout.contains("FINDINGS: 1"),
        "expected FINDINGS: 1 in stdout, got:\n{stdout}"
    );
}

#[test]
fn fresh_init_output_passes_privacy_sensor() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root = temp_dir.path();

    // Run do-harness init in a fresh directory
    let init_status = harness(root).arg("init").status().expect("run init");
    assert!(init_status.success(), "do-harness init failed");

    // Execute the native sensor against the fresh init workspace
    let output = privacy(root);

    assert!(
        output.status.success(),
        "fresh init output should pass helpers privacy, but failed with:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("FINDINGS: 0"),
        "expected FINDINGS: 0, got:\n{stdout}"
    );
}
