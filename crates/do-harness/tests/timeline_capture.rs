//! Capture-mode acceptance for `do-harness timeline` (issue #649).
//!
//! The native capture is the producer the renderer reads: one attempt per
//! directory, an explicit session binding, and a verification verdict that keeps
//! its exit code. These cases drive the real command.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use serde_json::Value;
use sha2::{Digest as _, Sha256};

mod support;

use support::timeline::{arg, capture_session, fixture};
use support::{harness, run};

/// Two captures in the same second, from different client namespaces and
/// different worktrees, with the same task id: the attempts must stay separate,
/// and each timeline must stay scoped to its own workspace.
#[test]
fn same_second_captures_in_separate_worktrees_do_not_collide() {
    let first_fixture = fixture();
    let second_fixture = fixture();
    for fixture in [&first_fixture, &second_fixture] {
        let (code, stdout, stderr) = run(harness(&fixture.root).args(["task", "add", "same task"]));
        assert_eq!(code, Some(0), "{stdout}\n{stderr}");
    }
    let first = capture_session(&first_fixture.root, "client-a", "session-shared");
    let second = capture_session(&second_fixture.root, "client-a", "session-shared");
    assert_ne!(
        first, second,
        "attempt directories must be unique per capture"
    );
    for evidence in [&first, &second] {
        let sidecar = evidence.with_extension("json.session.json");
        assert!(sidecar.is_file(), "{}", sidecar.display());
        let binding: Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
        assert_eq!(binding["client"], "client-a");
        assert_eq!(binding["session_id"], "session-shared");
        assert_eq!(binding["task_id"], 1);
        assert_eq!(
            binding["attempt_id"],
            evidence
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
        );
    }
    // Each workspace renders its own attempt; mixing them is refused.
    let (code, stdout, stderr) = run(harness(&first_fixture.root).args([
        "timeline",
        "--evidence",
        arg(&first),
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(0), "{stdout}\n{stderr}");
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        report["attempts"][0]["session"]["session_id"],
        "session-shared"
    );
    let (code, _, stderr) = run(harness(&first_fixture.root).args([
        "timeline",
        "--evidence",
        arg(&first),
        "--evidence",
        arg(&second),
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("one workspace"), "{stderr}");
}

/// The sidecar binds the exact artifact bytes: editing the evidence after a
/// capture is a conflict, not a silent relink.
#[test]
fn a_capture_binds_the_exact_evidence_bytes() {
    let fixture = fixture();
    let root = &fixture.root;
    let (code, stdout, stderr) = run(harness(root).args(["task", "add", "bytes"]));
    assert_eq!(code, Some(0), "{stdout}\n{stderr}");
    let evidence = capture_session(root, "client-a", "session-bytes");
    let sidecar = evidence.with_extension("json.session.json");
    let binding: Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
    let recorded = binding["evidence_sha256"].as_str().unwrap().to_owned();
    let bytes = std::fs::read(&evidence).unwrap();
    let recomputed = format!("sha256:{}", hex::encode(Sha256::digest(&bytes)));
    assert_eq!(recorded, recomputed);

    let mut document: Value = serde_json::from_slice(&bytes).unwrap();
    document["git_sha"] = Value::from("0000000000000000000000000000000000000000");
    std::fs::write(&evidence, document.to_string()).unwrap();
    let (code, _, stderr) =
        run(harness(root).args(["timeline", "--evidence", arg(&evidence), "--format", "json"]));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("conflicting session association"),
        "{stderr}"
    );
}

/// Capture arguments are a separate mode: a render needs `--evidence`, and a
/// capture refuses one.
#[test]
fn capture_and_render_inputs_are_mutually_exclusive() {
    let fixture = fixture();
    let root = &fixture.root;
    for args in [
        vec!["timeline"],
        vec!["timeline", "--capture"],
        vec!["timeline", "--capture", "--client", "c", "--session", "s"],
        vec![
            "timeline",
            "--capture",
            "--client",
            "c",
            "--session",
            "s",
            "--set",
            "gate",
            "--evidence",
            "x.json",
        ],
        vec![
            "timeline",
            "--client",
            "c",
            "--session",
            "s",
            "--set",
            "gate",
        ],
    ] {
        let (code, stdout, stderr) = run(harness(root).args(&args));
        assert_eq!(code, Some(2), "{args:?}\n{stdout}\n{stderr}");
    }
}

/// A resumed run reuses the session id but gets its own attempt, and a capture
/// that cannot complete verification writes no binding at all.
#[test]
fn a_resumed_capture_gets_a_new_attempt_and_an_incomplete_run_binds_nothing() {
    let fixture = fixture();
    let root = &fixture.root;
    let first = capture_session(root, "client-a", "session-resumed");
    let second = capture_session(root, "client-a", "session-resumed");
    assert_ne!(first, second);
    for evidence in [&first, &second] {
        assert!(evidence.with_extension("json.session.json").is_file());
    }

    let (code, stdout, stderr) = run(harness(root).args([
        "timeline",
        "--capture",
        "--client",
        "client-a",
        "--session",
        "session-missing-set",
        "--set",
        "no-such-set",
        "--task",
        "1",
    ]));
    assert_eq!(code, Some(2), "{stdout}\n{stderr}");
    let timeline = root.join(".do-harness/timeline");
    let leftovers: Vec<PathBuf> = std::fs::read_dir(&timeline)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        leftovers.len(),
        2,
        "a capture that produced no evidence must leave no attempt directory: {leftovers:?}"
    );
}

/// The status snapshot beside a capture must describe the artifact it was
/// captured with: a green attempt records a green snapshot, not one that reads
/// stale the moment it is written.
#[test]
fn a_captured_status_snapshot_agrees_with_its_artifact() {
    let fixture = fixture();
    let root = &fixture.root;
    let (code, stdout, stderr) = run(harness(root).args(["task", "add", "green capture"]));
    assert_eq!(code, Some(0), "{stdout}\n{stderr}");
    // The probe passes once the source carries the marker, so this capture is
    // green and must exit 0.
    std::fs::write(root.join("src/lib.rs"), support::timeline::EDITED).unwrap();
    let (code, stdout, stderr) = run(harness(root).args([
        "timeline",
        "--capture",
        "--client",
        "client-a",
        "--session",
        "session-green",
        "--set",
        "gate",
        "--task",
        "1",
    ]));
    assert_eq!(code, Some(0), "{stdout}\n{stderr}");
    let evidence = PathBuf::from(stdout.lines().last().unwrap());
    let snapshot: Value = serde_json::from_slice(
        &std::fs::read(evidence.parent().unwrap().join("status.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(snapshot["state"], "green", "{snapshot}");
    let binding: Value = serde_json::from_slice(
        &std::fs::read(evidence.with_extension("json.session.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(binding["task_id"], 1);
}

/// One captured attempt renders the same association from its artifact alone
/// and together with the status snapshot captured beside it, and rendering
/// writes nothing back to either file.
#[test]
fn a_capture_renders_from_its_evidence_and_with_its_status_snapshot() {
    let fixture = fixture();
    let root = &fixture.root;
    let (code, _, stderr) = run(harness(root).args(["task", "add", "render capture"]));
    assert_eq!(code, Some(0), "{stderr}");
    let evidence = capture_session(root, "client-a", "session-render");
    let status = evidence.parent().unwrap().join("status.json");
    let before = (
        std::fs::read(&evidence).unwrap(),
        std::fs::read(&status).unwrap(),
    );
    for args in [
        vec!["timeline", "--evidence", arg(&evidence), "--format", "json"],
        vec![
            "timeline",
            "--evidence",
            arg(&evidence),
            "--status",
            arg(&status),
            "--format",
            "json",
        ],
    ] {
        let (code, stdout, stderr) = run(harness(root).args(&args));
        assert_eq!(code, Some(0), "{args:?}\n{stdout}\n{stderr}");
        let report: Value = serde_json::from_str(&stdout).unwrap();
        let attempt = &report["attempts"][0];
        assert_eq!(attempt["task_id"], 1, "{report}");
        assert_eq!(attempt["session"]["client"], "client-a", "{report}");
        assert_eq!(
            attempt["session"]["session_id"], "session-render",
            "{report}"
        );
    }
    assert_eq!(
        before,
        (
            std::fs::read(&evidence).unwrap(),
            std::fs::read(&status).unwrap()
        ),
        "rendering must not rewrite the captured artifact or its status snapshot"
    );
}
