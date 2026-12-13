//! The fixture the release-derivation parity tests run against.
//!
//! One committed repository with a workspace manifest, one commit per fact the
//! policy reads, and a tag per release — the same shape
//! `scripts/release-manager.sh --self-test` builds, so both implementations can
//! be driven over identical history.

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

    /// Asserts the native derivation and the reference script agree byte for
    /// byte on `status` and on `next` in both formats.
    #[cfg(unix)]
    pub fn parity(&self, published: Option<&str>, label: &str) {
        let (code, stdout, stderr) = self.native(&status_args(published));
        assert_eq!(code, Some(0), "{label}: native status failed: {stderr}");
        assert_eq!(
            stdout,
            self.script(&status_args(published)),
            "{label}: status differs"
        );
        for format in ["text", "json"] {
            let args = next_args(format, published);
            let (code, stdout, stderr) = self.native(&args);
            assert_eq!(code, Some(0), "{label}: native next failed: {stderr}");
            assert_eq!(
                stdout,
                self.script(&args),
                "{label}: next --format {format} differs"
            );
        }
    }

    /// Without `bash` there is no reference to compare against, so the same
    /// report is asserted against itself: `status` renders the derivation, and
    /// `next --format json` carries one key per line of it. The policy
    /// assertions in each test still run everywhere.
    #[cfg(not(unix))]
    pub fn parity(&self, published: Option<&str>, label: &str) {
        let (code, stdout, stderr) = self.native(&status_args(published));
        assert_eq!(code, Some(0), "{label}: native status failed: {stderr}");
        assert!(
            stdout.contains("bump=") && stdout.contains("next="),
            "{label}: status printed no derivation: {stdout}"
        );
        let derivation = self.derivation(published);
        assert!(
            derivation["bump"].is_string(),
            "{label}: the derivation has no bump"
        );
    }

    /// Runs the reference script, asserting it succeeded.
    #[cfg(unix)]
    pub fn script(&self, args: &[&str]) -> String {
        let (code, stdout, stderr) = self.script_run(args);
        assert_eq!(
            code,
            Some(0),
            "release-manager.sh {args:?} failed: {stderr}"
        );
        stdout
    }

    /// Runs the reference script, returning `(exit code, stdout, stderr)`.
    #[cfg(unix)]
    pub fn script_run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = std::process::Command::new("bash");
        command
            .arg(script_path())
            .args(script_argv(args))
            .arg("--root")
            .arg(&self.root);
        crate::support::isolate_command(&mut command);
        run(&mut command)
    }

    /// Asserts the derived bump and next version, and parity with the script.
    pub fn expect(&self, label: &str, bump: &str, next: &str, published: Option<&str>) {
        let derivation = self.derivation(published);
        assert_eq!(derivation["bump"], bump, "{label}");
        assert_eq!(derivation["next"], next, "{label}");
        self.parity(published, label);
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

/// Path of the reference script in this checkout.
#[cfg(unix)]
fn script_path() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/release-manager.sh")
}

/// The reference script's argv for the same native invocation.
///
/// The script names its commands directly (`status`), while the native command
/// is a `release` subcommand (`release status`), and the script spells the plain
/// output format `plain` where every other command spells it `text`.
#[cfg(unix)]
fn script_argv(args: &[&str]) -> Vec<String> {
    let rest = match args.split_first() {
        Some((first, rest)) if *first == "release" => rest,
        _ => args,
    };
    rest.iter()
        .map(|arg| {
            if *arg == "text" {
                "plain".to_owned()
            } else {
                (*arg).to_owned()
            }
        })
        .collect()
}
