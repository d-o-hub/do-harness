//! `verify` must not warn about the build commit in a consumer repository.
//!
//! The warning exists for a harness development checkout, where the binary and
//! the tree are the same source and a stamp mismatch means the verdict
//! describes another commit. A released binary in an adopter's repository can
//! never match that repository's `HEAD`, so the hint there is unactionable noise
//! on every run (#810, #837). These fixtures drive the real binary: the test
//! build carries the harness's own build stamp while the fixtures commit their
//! own trees, which is exactly the mismatch that used to warn.

// A test asserts; a panic is the failure signal, and a fixture that cannot be
// created has no meaningful alternative result.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

#[path = "support/bin.rs"]
mod bin;

/// A sensor set that runs without a shell and without writing anything.
const CONFIG: &str = r#"
schema-version = 1

[signal-sets]
all = ["probe"]

[[sensors]]
name = "probe"
argv = ["true"]
timeout = 30
"#;

/// A committed git repository holding `CONFIG`, so `HEAD` exists and differs
/// from the build stamp this binary carries.
struct Fixture {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        std::fs::write(root.join("do-harness.toml"), CONFIG).unwrap();
        Self::commit(&root, name);
        Self { _dir: dir, root }
    }

    /// A tree that also carries a `crates/do-harness` manifest naming another
    /// package: an adopter may legitimately hold that path.
    fn with_foreign_crate(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        std::fs::write(root.join("do-harness.toml"), CONFIG).unwrap();
        std::fs::create_dir_all(root.join("crates/do-harness")).unwrap();
        std::fs::write(
            root.join("crates/do-harness/Cargo.toml"),
            "[package]\nname = \"adopter-tooling\"\n",
        )
        .unwrap();
        Self::commit(&root, name);
        Self { _dir: dir, root }
    }

    /// A tree whose `crates/do-harness` manifest names this package: the
    /// source-tree gate admits it, so the mismatch really does warn.
    fn harness_source_tree(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        std::fs::write(root.join("do-harness.toml"), CONFIG).unwrap();
        std::fs::create_dir_all(root.join("crates/do-harness")).unwrap();
        std::fs::write(
            root.join("crates/do-harness/Cargo.toml"),
            format!("[package]\nname = \"{}\"\n", env!("CARGO_PKG_NAME")),
        )
        .unwrap();
        Self::commit(&root, name);
        Self { _dir: dir, root }
    }

    fn commit(root: &Path, name: &str) {
        for args in [
            vec!["init", "-q", "-b", "main"],
            vec!["add", "-A"],
            vec![
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "-q",
                "-m",
                name,
            ],
        ] {
            let output = Command::new("git")
                .args(&args)
                .current_dir(root)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    /// Runs `verify --set all --simulate`, which plans without executing.
    fn verify(&self, quiet: bool, env_quiet: bool) -> (Option<i32>, String, String) {
        let mut command = bin::harness();
        command.arg("--root").arg(&self.root).args([
            "verify",
            "--set",
            "all",
            "--simulate",
            "--format",
            "json",
        ]);
        if quiet {
            command.arg("--quiet");
        }
        if env_quiet {
            command.env("DO_HARNESS_QUIET", "1");
        }
        let output = command.output().unwrap();
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }
}

#[test]
fn a_consumer_repository_never_sees_the_rebuild_hint() {
    let fixture = Fixture::new("consumer");

    let (code, stdout, stderr) = fixture.verify(false, false);
    assert_eq!(code, Some(0), "verify failed:\n{stdout}\n{stderr}");
    assert!(
        !stderr.contains("binary was built from"),
        "a released binary in an adopter's repository cannot act on its own \
         build commit, so the hint must stay out of the run:\n{stderr}"
    );
}

#[test]
fn a_foreign_crate_at_the_harness_path_does_not_re_enable_the_hint() {
    let fixture = Fixture::with_foreign_crate("foreign");

    let (code, _stdout, stderr) = fixture.verify(false, false);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        !stderr.contains("binary was built from"),
        "the path alone must not identify the harness sources:\n{stderr}"
    );
}

#[test]
fn quiet_and_the_env_switch_are_accepted_and_keep_the_run_green() {
    let fixture = Fixture::new("quiet");

    for (quiet, env_quiet) in [(true, false), (false, true)] {
        let (code, stdout, stderr) = fixture.verify(quiet, env_quiet);
        assert_eq!(
            code,
            Some(0),
            "silencing the hint must not change the verdict:\n{stdout}\n{stderr}"
        );
        assert!(
            !stderr.contains("binary was built from"),
            "quiet={quiet} env={env_quiet} still warned:\n{stderr}"
        );
    }
}

/// The build stamp the binary carries, when the build had one. A binary built
/// outside a checkout has none, and then no run can warn at all — the consumer
/// assertions below would hold for the wrong reason.
fn build_stamp() -> Option<String> {
    let output = bin::harness()
        .args(["version", "--format", "json"])
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    value["commit"].as_str().map(str::to_owned)
}

#[test]
fn a_harness_source_tree_still_warns_and_quiet_silences_it() {
    if build_stamp().is_none() {
        // No stamp means no comparison anywhere; the consumer cases then hold
        // trivially, so there is nothing this fixture could prove here.
        return;
    }
    let fixture = Fixture::harness_source_tree("self");

    let (code, _stdout, stderr) = fixture.verify(false, false);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stderr.contains("binary was built from"),
        "the hint must reach a harness source checkout, or the suppression \
         everywhere else proves nothing:\n{stderr}"
    );

    let (code, _stdout, stderr) = fixture.verify(true, false);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        !stderr.contains("binary was built from"),
        "--quiet must silence the hint:\n{stderr}"
    );
}
