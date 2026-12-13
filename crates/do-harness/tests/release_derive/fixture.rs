//! The fixture the release-derivation policy tests run against.
//!
//! One committed repository with a workspace manifest, one commit per fact the
//! policy reads, and a tag per release. Since the derivation became the only
//! implementation (#679) the expectations are literal: each case names the bump
//! and the version it must produce, and [`Fixture::surfaces_agree`] holds the
//! two output surfaces to each other.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use serde_json::Value;
use tempfile::{TempDir, tempdir};

use crate::support::{git, harness, run};

/// The version the seed manifest carries when a fixture does not name one.
pub const SEED: &str = "0.3.0";

/// A committed repository with a workspace manifest and a tag per release.
pub struct Fixture {
    _dir: TempDir,
    pub root: PathBuf,
}

impl Fixture {
    /// Seeds a one-commit repository at `version`, tagged `v<version>`.
    pub fn new(version: &str) -> Self {
        let dir = tempdir().unwrap();
        let root = dir.path().to_path_buf();
        git(&root, &["init", "-q", "-b", "main"]);
        let fixture = Self { _dir: dir, root };
        fixture.write("Cargo.toml", &manifest(version));
        fixture.commit("chore: seed");
        fixture.tag(&format!("v{version}"));
        fixture
    }

    /// Runs `git`, asserting success.
    pub fn git(&self, args: &[&str]) {
        git(&self.root, args);
    }

    /// Writes `body` to `path`, creating parent directories.
    pub fn write(&self, path: &str, body: &str) {
        let target = self.root.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(target, body).unwrap();
    }

    /// Stages everything and commits `message`, empty or not.
    pub fn commit(&self, message: &str) {
        git(&self.root, &["add", "-A"]);
        git(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", message],
        );
    }

    pub fn tag(&self, tag: &str) {
        git(&self.root, &["tag", tag]);
    }

    /// Applies `version` the way a release pull request would, then tags it.
    pub fn release(&self, version: &str) {
        self.write("Cargo.toml", &manifest(version));
        self.commit(&format!("chore(release): v{version}"));
        self.tag(&format!("v{version}"));
    }

    /// Runs the native command, returning `(exit code, stdout, stderr)`.
    pub fn native(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = harness(&self.root);
        command.args(args);
        run(&mut command)
    }

    /// The native derivation as JSON, asserting the run succeeded.
    pub fn derivation(&self, published: Option<&str>) -> Value {
        let (code, stdout, stderr) = self.native(&next_args("json", published));
        assert_eq!(code, Some(0), "native derivation failed: {stderr}");
        serde_json::from_str(&stdout).expect("native derivation is JSON")
    }

    /// The two output surfaces must report one derivation: `status` prints a
    /// `key=value` line per field and `next` carries the same object, so a field
    /// that drifts between them is a divergence a reader would hit.
    pub fn surfaces_agree(&self, published: Option<&str>, label: &str) {
        let (code, status, stderr) = self.native(&status_args(published));
        assert_eq!(code, Some(0), "{label}: native status failed: {stderr}");
        let derivation = self.derivation(published);
        let fields = derivation.as_object().expect("the derivation is an object");
        for (key, value) in fields {
            let rendered = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            assert!(
                status.contains(&format!("{key}={rendered}")),
                "{label}: status does not report {key}={rendered}: {status}"
            );
        }
        for format in ["text", "json"] {
            let args = next_args(format, published);
            let (code, stdout, stderr) = self.native(&args);
            assert_eq!(code, Some(0), "{label}: native next failed: {stderr}");
            if format == "text" {
                assert_eq!(stdout, status, "{label}: status and next disagree");
            }
        }
    }

    /// Asserts the derived bump and next version, and that both surfaces agree.
    pub fn expect(&self, label: &str, bump: &str, next: &str, published: Option<&str>) {
        let derivation = self.derivation(published);
        assert_eq!(derivation["bump"], bump, "{label}");
        assert_eq!(derivation["next"], next, "{label}");
        self.surfaces_agree(published, label);
    }
}

/// A workspace manifest at `version`, in the shape both readers parse.
pub fn manifest(version: &str) -> String {
    format!(
        "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{version}\"\nedition = \"2024\"\n"
    )
}

/// The `release status` argv, with `--published` when the caller supplies one.
pub fn status_args(published: Option<&str>) -> Vec<&str> {
    let mut args = vec!["release", "status"];
    if let Some(list) = published {
        args.extend(["--published", list]);
    }
    args
}

/// The `release next` argv for `format`, with `--published` when supplied.
pub fn next_args<'a>(format: &'a str, published: Option<&'a str>) -> Vec<&'a str> {
    let mut args = vec!["release", "next", "--format", format];
    if let Some(list) = published {
        args.extend(["--published", list]);
    }
    args
}

/// The `release eligible` argv for one gate question.
pub fn eligible_args<'a>(count: &'a str, bump: &'a str, force: bool) -> Vec<&'a str> {
    let mut args = vec!["release", "eligible", count, bump];
    if force {
        args.push("--force");
    }
    args
}
