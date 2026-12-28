//! Adopter-facing proofs for `release scaffold` (#916).
//!
//! The generator ships a deliverable into another repository, so the properties
//! are asserted on its output rather than on its internals: a run writes the two
//! workflows, the runbook, and the `[release]` table; both workflows parse as
//! YAML and carry the detected matrix; a second run changes nothing; an edited
//! file is skipped until `--force`; a dry run writes nothing; and the generated
//! `[release]` table is one `release prepare` can apply and `release next` can
//! read — the end-to-end claim that the scaffold produces a working adoption
//! rather than a plausible file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::{Path, PathBuf};

use serde_norway::Value;
use tempfile::{TempDir, tempdir};

use support::{git, harness, run};

/// A Cargo workspace with one publishable member crate.
const WORKSPACE: &str = "\
[workspace]
members = [\"crates/app\"]

[workspace.package]
version = \"1.4.2\"
edition = \"2021\"
";

/// The member crate the workspace publishes.
const MEMBER: &str = "\
[package]
name = \"acme-app\"
version.workspace = true
edition.workspace = true
";

/// A single-crate manifest whose version comes from a `VERSION` file instead.
const SINGLE_CRATE: &str = "\
[package]
name = \"acme-canvas\"
version = \"0.1.0\"
edition = \"2021\"
";

/// A repository fixture: files on disk, and commands run against it.
struct Fixture {
    _dir: TempDir,
    root: PathBuf,
}

impl Fixture {
    /// Seeds `files` into a fresh temporary repository.
    fn new(files: &[(&str, &str)]) -> Self {
        let dir = tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let fixture = Self { _dir: dir, root };
        for (path, body) in files {
            fixture.write(path, body);
        }
        fixture
    }

    /// A committed repository with a history, for the derivation.
    fn committed(files: &[(&str, &str)]) -> Self {
        let fixture = Self::new(files);
        git(&fixture.root, &["init", "-q", "-b", "main"]);
        git(&fixture.root, &["add", "-A"]);
        git(&fixture.root, &["commit", "-q", "-m", "chore: seed"]);
        fixture
    }

    /// Writes `body` to `path`, creating parent directories.
    fn write(&self, path: &str, body: &str) {
        let target = self.root.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(target, body).unwrap();
    }

    /// Reads `path` back.
    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap()
    }

    /// Whether `path` exists.
    fn exists(&self, path: &str) -> bool {
        self.root.join(path).exists()
    }

    /// Runs `git` in the fixture, asserting success.
    fn git(&self, args: &[&str]) {
        git(&self.root, args);
    }

    /// Runs the harness, returning `(exit code, stdout, stderr)`.
    fn native(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = harness(&self.root);
        command.args(args);
        run(&mut command)
    }

    /// Runs the harness and requires exit 0.
    fn ok(&self, args: &[&str]) -> String {
        let (code, stdout, stderr) = self.native(args);
        assert_eq!(code, Some(0), "{args:?} failed: {stderr}");
        stdout
    }
}

/// Parses a generated workflow, proving it is YAML a runner can read.
fn workflow(root: &Path, relative: &str) -> Value {
    let body = std::fs::read_to_string(root.join(relative)).unwrap();
    serde_norway::from_str(&body).unwrap_or_else(|error| {
        panic!("{relative} is not valid YAML: {error}\n{body}");
    })
}

#[test]
fn a_run_writes_the_workflows_the_runbook_and_the_release_table() {
    let fixture = Fixture::new(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)]);

    let stdout = fixture.ok(&["release", "scaffold"]);

    assert!(
        stdout.contains("version: 1.4.2 (Cargo.toml cargo-workspace-version)"),
        "the report must name the version source it used: {stdout}"
    );
    assert!(
        stdout.contains("publish: github-release, crates-io"),
        "a publishable workspace must report both destinations: {stdout}"
    );
    for created in [
        "created .github/workflows/release.yml",
        "created .github/workflows/auto-release.yml",
        "created plans/release-workflow.md",
        "created do-harness.toml",
    ] {
        assert!(stdout.contains(created), "missing '{created}': {stdout}");
    }

    let release = workflow(&fixture.root, ".github/workflows/release.yml");
    let jobs = release.get("jobs").expect("the workflow has jobs");
    assert!(
        jobs.get("build").is_some(),
        "the release workflow must build something"
    );
    let body = fixture.read(".github/workflows/release.yml");
    for target in [
        "x86_64-unknown-linux-musl",
        "aarch64-unknown-linux-musl",
        "x86_64-apple-darwin",
        "aarch64-apple-darwin",
        "x86_64-pc-windows-msvc",
    ] {
        assert!(body.contains(target), "the matrix lost {target}");
    }
    assert!(
        body.contains("cargo publish --locked"),
        "a publishable workspace must publish to crates.io"
    );
    assert!(
        body.contains("musl-tools")
            && body.contains("CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER"),
        "the static ARM entry needs its cross toolchain and linker override"
    );

    let propose = workflow(&fixture.root, ".github/workflows/auto-release.yml");
    assert!(
        propose.get("jobs").is_some(),
        "the proposal workflow must have a job"
    );
    let body = fixture.read(".github/workflows/auto-release.yml");
    assert!(
        body.contains("do-harness release next") && body.contains("release eligible"),
        "the proposal workflow must call the derivation, not restate it"
    );

    let table = fixture.read("do-harness.toml");
    assert!(
        table.contains("[release]") && table.contains("kind = \"cargo-workspace-version\""),
        "the generated table must declare the detected source:\n{table}"
    );
    assert!(
        fixture.exists("plans/release-workflow.md"),
        "the runbook must be written beside the workflows"
    );
}

#[test]
fn a_second_run_changes_nothing_and_an_edited_file_needs_force() {
    let fixture = Fixture::new(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)]);
    fixture.ok(&["release", "scaffold"]);

    let stdout = fixture.ok(&["release", "scaffold"]);
    assert!(
        stdout.contains("unchanged .github/workflows/release.yml"),
        "identical artifacts must not be rewritten: {stdout}"
    );
    assert!(
        stdout.contains("skipped do-harness.toml"),
        "the declared table must not be appended twice: {stdout}"
    );
    assert_eq!(
        fixture.read("do-harness.toml").matches("[release]").count(),
        1,
        "a second run appended the [release] table again"
    );

    fixture.write(".github/workflows/release.yml", "edited by a maintainer\n");
    let stdout = fixture.ok(&["release", "scaffold"]);
    assert!(
        stdout.contains(
            "skipped .github/workflows/release.yml (already exists; pass --force to overwrite)"
        ),
        "an edited workflow must be skipped with its remedy: {stdout}"
    );
    assert_eq!(
        fixture.read(".github/workflows/release.yml"),
        "edited by a maintainer\n",
        "the skipped workflow was nevertheless rewritten"
    );

    let stdout = fixture.ok(&["release", "scaffold", "--force"]);
    assert!(
        stdout.contains("overwritten .github/workflows/release.yml"),
        "--force must replace the edited workflow: {stdout}"
    );
    assert!(
        workflow(&fixture.root, ".github/workflows/release.yml")
            .get("jobs")
            .is_some(),
        "the forced write must restore a workflow"
    );
}

#[test]
fn a_dry_run_reports_the_plan_and_writes_nothing() {
    let fixture = Fixture::new(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)]);

    let stdout = fixture.ok(&["release", "scaffold", "--dry-run"]);

    assert!(
        stdout.contains("would create .github/workflows/release.yml"),
        "a dry run must report what it would do: {stdout}"
    );
    assert!(
        !fixture.exists(".github/workflows/release.yml") && !fixture.exists("do-harness.toml"),
        "a dry run wrote to the checkout"
    );
}

#[test]
fn an_unsupported_stack_and_a_missing_version_are_refused() {
    let fixture = Fixture::new(&[("README.md", "# no manifest here\n")]);
    let (code, stdout, stderr) = fixture.native(&["release", "scaffold"]);
    assert_eq!(code, Some(1), "a stack the generator cannot read must fail");
    assert!(
        stderr.contains("no supported ecosystem"),
        "the refusal must name the problem: {stderr}{stdout}"
    );

    let fixture = Fixture::new(&[("package.json", "{\n  \"name\": \"acme\"\n}\n")]);
    let (code, _, stderr) = fixture.native(&["release", "scaffold"]);
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains("cannot find a version source"),
        "a versionless package must be refused by name: {stderr}"
    );
}

#[test]
fn the_generated_table_is_one_release_prepare_applies() {
    let fixture = Fixture::new(&[
        ("Cargo.toml", SINGLE_CRATE),
        ("VERSION", "0.1.0\n"),
        ("crates/app/Cargo.toml", MEMBER),
    ]);

    let stdout = fixture.ok(&["release", "scaffold", "--version-source", "file-version"]);
    assert!(
        stdout.contains("version: 0.1.0 (VERSION file-version)"),
        "the override must choose the VERSION file: {stdout}"
    );
    let table = fixture.read("do-harness.toml");
    assert!(
        table.contains("kind = \"file-version\"") && table.contains("path = \"VERSION\""),
        "the generated table must declare the VERSION file:\n{table}"
    );

    let stdout = fixture.ok(&["release", "prepare", "0.2.0", "--no-lock"]);
    assert_eq!(stdout, "applied 0.2.0 (was 0.1.0)\n");
    assert_eq!(fixture.read("VERSION"), "0.2.0\n");
}

#[test]
fn release_next_reads_the_version_source_the_table_declares() {
    let fixture = Fixture::committed(&[
        ("Cargo.toml", SINGLE_CRATE),
        ("VERSION", "0.5.0\n"),
        ("crates/app/Cargo.toml", MEMBER),
        (
            "do-harness.toml",
            "[release]\n\n[[release.targets]]\npath = \"VERSION\"\nkind = \"file-version\"\n",
        ),
    ]);
    fixture.git(&["tag", "v0.5.0"]);
    fixture.write("src/lib.rs", "pub fn added() {}\n");
    fixture.git(&["add", "-A"]);
    fixture.git(&["commit", "-q", "-m", "feat: add the canvas renderer"]);

    let stdout = fixture.ok(&["release", "next"]);

    assert!(
        stdout.contains("current=0.5.0"),
        "the derivation must read the declared source, not the manifest: {stdout}"
    );
    assert!(
        stdout.contains("bump=minor"),
        "a feature after a tagged release cuts a minor bump: {stdout}"
    );
}

/// The reliability chain the generated release workflow enforces (#682): the
/// journal the preflight records, the registry wait between the crates.io
/// publication and the `GitHub` Release, the consumer-side check, and the
/// receipt that posts only when everything ahead of it concluded — and no
/// step anywhere that tags or merges, which stay human actions.
#[test]
fn the_generated_release_carries_the_reliability_chain() {
    let fixture = Fixture::new(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)]);
    fixture.ok(&["release", "scaffold"]);

    let release = workflow(&fixture.root, ".github/workflows/release.yml");
    let jobs = release.get("jobs").expect("the workflow has jobs");
    for job in [
        "preflight",
        "build",
        "publish-github-release",
        "publish-crates-io",
        "consumer-check",
        "receipt",
    ] {
        assert!(jobs.get(job).is_some(), "the chain lost the {job} job");
    }
    assert_eq!(
        jobs.get("publish-github-release")
            .and_then(|job| job.get("needs"))
            .and_then(|needs| needs.as_sequence())
            .map(|needs| {
                needs
                    .iter()
                    .map(|need| need.as_str().unwrap_or("").to_owned())
                    .collect::<Vec<_>>()
            }),
        Some(vec!["build".to_owned(), "publish-crates-io".to_owned()]),
        "the GitHub Release must wait on the crates.io publication and its registry check"
    );
    assert_eq!(
        jobs.get("receipt")
            .and_then(|job| job.get("needs"))
            .and_then(|needs| needs.as_sequence())
            .map(|needs| {
                needs
                    .iter()
                    .map(|need| need.as_str().unwrap_or("").to_owned())
                    .collect::<Vec<_>>()
            }),
        Some(vec!["consumer-check".to_owned()]),
        "the receipt must wait on the consumer-side check"
    );

    let body = fixture.read(".github/workflows/release.yml");
    for present in [
        "release journal record",
        "Wait until the registry serves the version",
        "Add the crate from the registry",
        "Download the release assets",
        "release/verified/${GITHUB_REF_NAME}",
        "skip npm-platform npm",
    ] {
        assert!(body.contains(present), "the chain lost: {present}");
    }

    let propose = fixture.read(".github/workflows/auto-release.yml");
    for forbidden in ["git tag", "gh pr merge", "--auto-merge"] {
        assert!(
            !body.contains(forbidden) && !propose.contains(forbidden),
            "the generated workflows must never contain {forbidden}: tagging and merging stay \
             human actions"
        );
    }
}
