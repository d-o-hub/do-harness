//! Integration tests for `do-harness helpers magic-numbers` (#800).
//!
//! The native scanner replaces `scripts/check-magic-numbers.sh` (and the
//! Python checker it wrapped), so these fixtures pin the output contract the
//! sensor consumed: one `file:line: literal` per finding, a print limit with a
//! `... N more` summary, the `FINDINGS:` ratchet marker, and exit 0 for a
//! successful scan — the blessed baseline, not the exit code, is the verdict.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

mod support;

/// The harness binary under test (cargo sets this for integration tests).
fn harness() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_do-harness"))
}

/// Runs the native scanner against `root`.
fn run(root: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let mut command = Command::new(harness());
    support::isolate_command(&mut command);
    let output = command
        .arg("--root")
        .arg(root)
        .args(["helpers", "magic-numbers"])
        .args(args)
        .current_dir(root)
        .output()
        .expect("run magic-numbers");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The `file:line: literal` report line, with this platform's separator in the
/// relative path (the reference script printed the OS path).
fn reported(path: &str, line: usize, literal: &str) -> String {
    let relative: PathBuf = path.split('/').collect();
    format!("{}:{line}: {literal}", relative.display())
}

/// Creates a fixture tree; `(relative path, content)` pairs.
fn fixture(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    for (relative, content) in files {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }
    (dir, root)
}

#[test]
fn reports_a_meaningful_literal_with_the_findings_marker() {
    let (_dir, root) = fixture(&[("src/lib.rs", "pub fn timeout() -> u64 {\n    30\n}\n")]);

    let (code, stdout, stderr) = run(&root, &[]);

    assert_eq!(code, Some(0), "a scan is not a verdict:\n{stderr}");
    assert!(
        stdout.contains(&reported("src/lib.rs", 2, "30")),
        "expected `file:line: literal`, got:\n{stdout}"
    );
    assert!(
        stdout.contains("FINDINGS: 1"),
        "expected the ratchet marker, got:\n{stdout}"
    );
    assert!(stderr.is_empty(), "diagnostics stayed on stdout: {stderr}");
}

#[test]
fn conventional_values_and_declarations_are_clean() {
    let (_dir, root) = fixture(&[(
        "src/lib.rs",
        "const RETRIES: usize = 30;\nstatic WINDOW: usize = 60;\n\npub fn index() -> usize { 0 }\npub fn next(i: usize) -> usize { i + 1 }\n",
    )]);

    let (code, stdout, _stderr) = run(&root, &[]);

    assert_eq!(code, Some(0));
    assert!(
        stdout.contains("FINDINGS: 0"),
        "expected no findings, got:\n{stdout}"
    );
}

#[test]
fn limit_caps_the_printed_findings_but_not_the_count() {
    let (_dir, root) = fixture(&[(
        "src/lib.rs",
        "pub fn a() -> u64 { 30 }\npub fn b() -> u64 { 40 }\npub fn c() -> u64 { 50 }\n",
    )]);

    let (_code, limited, _stderr) = run(&root, &["--limit", "1"]);
    assert!(
        limited.contains(&reported("src/lib.rs", 1, "30")),
        "expected the first finding, got:\n{limited}"
    );
    assert!(
        limited.contains("... 2 more (see plans/baselines.json for the ceiling)"),
        "expected the bounded-report summary, got:\n{limited}"
    );
    assert!(
        limited.contains("FINDINGS: 3"),
        "the count must cover every finding, got:\n{limited}"
    );

    let (_code, full, _stderr) = run(&root, &["--limit", "0"]);
    assert!(
        full.contains(&reported("src/lib.rs", 3, "50")) && !full.contains("... "),
        "`--limit 0` prints every finding, got:\n{full}"
    );
}

#[test]
fn pruned_directories_are_not_scanned() {
    let (_dir, root) = fixture(&[
        ("src/lib.rs", "pub fn ok() -> u64 { 0 }\n"),
        ("vendor/dep/src/lib.rs", "pub fn v() -> u64 { 30 }\n"),
        ("target/debug/gen.rs", "pub fn t() -> u64 { 40 }\n"),
        (".do-harness/state.rs", "pub fn s() -> u64 { 50 }\n"),
    ]);

    let (_code, stdout, _stderr) = run(&root, &[]);

    assert!(
        stdout.contains("FINDINGS: 0"),
        "pruned trees must not contribute findings, got:\n{stdout}"
    );
}

#[test]
fn usage_failure_prints_no_findings_marker() {
    let (_dir, root) = fixture(&[("src/lib.rs", "pub fn a() -> u64 { 30 }\n")]);

    let (code, stdout, stderr) = run(&root, &["--limit", "not-a-count"]);

    assert_eq!(code, Some(2), "a usage error exits 2: {stderr}");
    assert!(
        !stdout.contains("FINDINGS:"),
        "a discovery failure must never read as a metric verdict:\n{stdout}"
    );
}
