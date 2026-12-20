//! Timeline fixture: a real workspace, real attempts, and real captures.
//!
//! Two test binaries share it (rendering and capture), because the fixture is
//! the contract both exercise: a git workspace whose single sensor passes only
//! after an edit.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{assert_exit, git, harness, run};

/// The fixture's source before the edit: no marker, so the probe fails.
pub const SOURCE: &str = "fn plain() {}\n";

/// The edit that flips the sensor and makes the first attempt stale.
pub const EDITED: &str = "const MARKER: u8 = 1;\nfn plain() {}\n";

/// A committed workspace plus a directory that holds the saved artifacts.
///
/// The fixture is a git repository so a run records an established input
/// manifest, and the artifacts live outside it so saving an artifact never
/// changes the workspace the run was measured against.
pub struct Fixture {
    _repo: tempfile::TempDir,
    _artifacts: tempfile::TempDir,
    pub root: PathBuf,
    pub artifacts: PathBuf,
}

impl Fixture {
    pub fn evidence(&self, name: &str) -> PathBuf {
        self.artifacts.join(name)
    }
}

pub fn capture_session(root: &Path, client: &str, session: &str) -> PathBuf {
    let (code, stdout, stderr) = run(harness(root).args([
        "timeline",
        "--capture",
        "--client",
        client,
        "--session",
        session,
        "--set",
        "gate",
        "--task",
        "1",
    ]));
    // The fixture's probe fails until the source is edited, so a captured red
    // attempt still exits 1 — the binding is written either way.
    assert_exit(
        "a captured red attempt must exit 1",
        code,
        &[1],
        &stdout,
        &stderr,
    );
    let evidence = PathBuf::from(stdout.lines().last().unwrap());
    assert!(evidence.is_file(), "{stdout}\n{stderr}");
    evidence
}

pub fn arg(path: &Path) -> &str {
    path.to_str().expect("utf-8 fixture path")
}

/// A workspace whose single sensor passes only once `allow` exists.
pub fn fixture() -> Fixture {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path().to_path_buf();
    let artifacts_dir = tempfile::tempdir().unwrap();
    // The probe is a `git` lookup, not a shell script: a POSIX shell is not part
    // of the contract a fixture may assume, and `git` is required by every
    // fixture here anyway. It passes only once the source carries the marker.
    let config = "[signal-sets]\ngate = [\"probe\"]\n\n[[sensors]]\nname = \"probe\"\n\
                  argv = [\"git\", \"grep\", \"--quiet\", \"-e\", \"MARKER\", \"--\", \"src\"]\n";
    std::fs::write(root.join("do-harness.toml"), config).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), SOURCE).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "fixture"]);
    let artifacts = artifacts_dir.path().to_path_buf();
    Fixture {
        _repo: repo,
        _artifacts: artifacts_dir,
        root,
        artifacts,
    }
}

/// Runs `verify --record` for one attempt and returns its exit code.
pub fn record_attempt(root: &Path, evidence: &Path) -> Option<i32> {
    let (code, stdout, stderr) = run(harness(root)
        .arg("verify")
        .arg("--set")
        .arg("gate")
        .arg("--record")
        .arg("--global")
        .arg("--evidence")
        .arg(evidence));
    assert_exit(
        "verify must decide pass/fail, not error",
        code,
        &[0, 1],
        &stdout,
        &stderr,
    );
    code
}

/// Captures `status --format json` against one artifact.
pub fn status(root: &Path, evidence: &Path) -> Value {
    let (code, stdout, stderr) = run(harness(root)
        .arg("status")
        .arg("--set")
        .arg("gate")
        .arg("--evidence")
        .arg(evidence)
        .arg("--format")
        .arg("json"));
    // Red and stale are verdicts (exit 1), not command failures: the snapshot
    // is exactly what the timeline must render.
    assert_exit(
        "status must report freshness, not fail",
        code,
        &[0, 1],
        &stdout,
        &stderr,
    );
    serde_json::from_str(&stdout).expect("status json")
}
