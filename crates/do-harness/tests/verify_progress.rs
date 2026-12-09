//! `verify` announces each sensor before it runs.
//!
//! Verdicts are printed from the finished report, so a run whose first slow
//! sensor never returns produced no output at all: the pre-push hook sat silent
//! for hours because nothing said which sensor was in flight (#767). The
//! announce line goes to stderr so the text report on stdout - or its single
//! JSON object under `--format json` - keeps its shape.

#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "support/bin.rs"]
mod bin;

/// Writes a one-sensor config into a scratch git repository.
fn scratch() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).expect("create repo dir");
    let status = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status()
        .expect("spawn git");
    assert!(status.success(), "git init failed");
    std::fs::write(
        root.join("do-harness.toml"),
        "[[sensors]]\nname = \"probe\"\nargv = [\"bash\", \"-c\", \"exit 0\"]\n",
    )
    .expect("write config");
    (dir, root)
}

#[test]
fn verify_announces_a_sensor_before_its_verdict() {
    let (_dir, root) = scratch();
    let output = bin::harness()
        .args([
            "verify",
            "--only",
            "probe",
            "--root",
            root.to_str().expect("utf-8 root"),
        ])
        .output()
        .expect("run verify");

    let stderr = String::from_utf8(output.stderr).expect("utf-8 stderr");
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(
        output.status.success(),
        "verify must pass:\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains("RUN  probe"),
        "the sensor must be announced while it runs:\n{stderr}"
    );
    assert!(
        stdout.contains("PASS  probe"),
        "the verdict still belongs to stdout:\n{stdout}"
    );
}

#[test]
fn json_mode_keeps_progress_on_stderr() {
    let (_dir, root) = scratch();
    let output = bin::harness()
        .args([
            "verify",
            "--only",
            "probe",
            "--format",
            "json",
            "--root",
            root.to_str().expect("utf-8 root"),
        ])
        .output()
        .expect("run verify");

    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let stderr = String::from_utf8(output.stderr).expect("utf-8 stderr");
    assert!(
        serde_json::from_str::<serde_json::Value>(&stdout).is_ok(),
        "stdout carries exactly one JSON object:\n{stdout}"
    );
    assert!(
        stderr.contains("RUN  probe"),
        "progress must not corrupt the JSON payload:\n{stderr}"
    );
}
