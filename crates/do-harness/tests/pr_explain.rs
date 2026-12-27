//! `pr explain` against the real binary and a recording `gh` (#891).
//!
//! The pilot's strictest claim is about what the command does *not* do: it
//! never calls `gh`, including under `--dry-run`, and a malformed repository
//! policy is a configuration diagnostic (exit 2) rather than a report. A
//! recording stub proves the first; the exit code proves the second.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/bin.rs"]
mod bin;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Records every `gh` invocation, so "zero calls" is testable.
const GH_STUB: &str = "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$GH_RECORD\"\nexit 0\n";

/// A scratch workspace with a `do-harness.toml` and a recording `gh` on PATH.
struct Fixture {
    root: tempfile::TempDir,
    stub: tempfile::TempDir,
    record: PathBuf,
}

impl Fixture {
    fn new(config: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("do-harness.toml"), config).unwrap();
        let stub = tempfile::tempdir().unwrap();
        let gh = stub.path().join("gh");
        std::fs::write(&gh, GH_STUB).unwrap();
        let mut permissions = std::fs::metadata(&gh).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&gh, permissions).unwrap();
        let record = stub.path().join("gh-calls.log");
        Self { root, stub, record }
    }

    fn dir(&self) -> &Path {
        self.root.path()
    }

    /// Runs `pr explain` with the given extra arguments.
    fn run(&self, args: &[&str]) -> std::process::Output {
        let path = format!(
            "{}:{}",
            self.stub.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        bin::harness()
            .args(["pr", "explain"])
            .args(args)
            .current_dir(self.dir())
            .env("PATH", path)
            .env("GH_RECORD", &self.record)
            .output()
            .unwrap()
    }

    /// The recorded `gh` invocations; empty when the command never shelled out.
    fn gh_calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.record)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

#[test]
fn explaining_never_calls_gh_not_even_in_dry_run() {
    let fixture = Fixture::new("[pr]\nauthor_policy = \"owned-or-external-green\"\n");
    for args in [
        vec!["--format", "json"],
        vec!["--dry-run"],
        vec!["--dry-run", "--format", "json", "--author-policy", "owned"],
    ] {
        let output = fixture.run(&args);
        assert!(
            output.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            fixture.gh_calls(),
            Vec::<String>::new(),
            "{args:?} called gh"
        );
    }
}

#[test]
fn a_valid_flag_is_reported_over_the_declared_value() {
    let fixture = Fixture::new("[pr]\nauthor_policy = \"owned-or-external-green\"\n");
    let output = fixture.run(&["--author-policy", "owned", "--format", "json"]);
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["declared"], "owned-or-external-green");
    assert_eq!(report["override"], "owned");
    assert_eq!(report["effective"], "owned");
    assert_eq!(report["effective_source"], "flag");
    assert_eq!(fixture.gh_calls(), Vec::<String>::new());
}

#[test]
fn a_malformed_repository_policy_exits_two_without_touching_gh() {
    let fixture = Fixture::new("[pr]\nauthor_policy = \"bogus\"\n");
    // The combined case the pilot names: a valid flag must not hide the broken
    // repository setting it skips.
    for args in [vec![], vec!["--author-policy", "owned"], vec!["--dry-run"]] {
        let output = fixture.run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?} must be a usage error: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("[pr] author_policy"), "{stderr}");
        assert!(stderr.contains("owned-or-external-green"), "{stderr}");
        assert_eq!(
            fixture.gh_calls(),
            Vec::<String>::new(),
            "{args:?} called gh"
        );
    }
    assert!(
        !fixture.dir().join(".do-harness").exists(),
        "an explanation never creates sweep state"
    );
}

#[test]
fn an_unreadable_declaration_exits_two_without_touching_gh() {
    let fixture = Fixture::new("[pr]\nauthor_policy = \"owned\"\n");
    std::fs::write(fixture.dir().join("do-harness.toml"), [0xff_u8, 0xfe]).unwrap();
    // A valid flag still cannot explain a file the command could not read.
    for args in [vec![], vec!["--author-policy", "owned-or-external-green"]] {
        let output = fixture.run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?} must be a usage error: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("do-harness.toml"), "{stderr}");
        assert_eq!(
            fixture.gh_calls(),
            Vec::<String>::new(),
            "{args:?} called gh"
        );
    }
}
