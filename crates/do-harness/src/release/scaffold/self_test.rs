//! Hermetic can-fail proofs for `release scaffold`.
//!
//! Every fixture is a temporary directory, so the proof runs in any repository
//! and never reads the caller's checkout, and the network is never touched. Each
//! block states the property and then tries to break it: the detection is proven
//! to read the Cargo workspace table, a single-crate manifest, a `VERSION` file,
//! a `package.json`, and a Python `__version__`; the rendered workflows are proven
//! to parse as YAML, to carry the detected facts, and to name the tool's own
//! repository only on the install line; and the write rules are proven to refuse
//! an overwrite without `--force` while an unchanged file stays untouched.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use tempfile::TempDir;

use crate::helpers::repo_links;

use super::detect::{self, Ecosystem, Overrides, PublishTarget};
use super::render;
use super::{Options, scaffold};

/// A Cargo workspace with a publishable member crate.
const WORKSPACE: &str = "\
[workspace]
members = [\"crates/app\"]

[workspace.package]
version = \"1.4.2\"
edition = \"2021\"
";

/// The member crate that makes the workspace publishable.
const MEMBER: &str = "\
[package]
name = \"acme-app\"
version.workspace = true
edition.workspace = true
";

/// A single-crate manifest, the shape rust-ascii-canvas has.
const SINGLE_CRATE: &str = "\
[package]
name = \"acme-canvas\"
version = \"0.3.1\"
edition = \"2021\"
";

/// A Node package that is not private.
const PACKAGE_JSON: &str = "{\n  \"name\": \"acme-widget\",\n  \"version\": \"2.0.0\"\n}\n";

/// A Python package that declares its version in the import module.
const PY_INIT: &str = "__version__ = \"0.9.0\"\n";

/// Runs every proof, returning the summary line on success.
pub(super) fn run() -> Result<()> {
    prove_detection()?;
    prove_rendering()?;
    prove_write_rules()?;
    prove_refusals()?;
    Ok(())
}

/// A temporary repository seeded with `files`.
fn fixture(files: &[(&str, &str)]) -> Result<TempDir> {
    let dir = tempfile::tempdir().context("failed to create the self-test workspace")?;
    for (path, body) in files {
        let target = dir.path().join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        std::fs::write(&target, body)
            .with_context(|| format!("cannot write {}", target.display()))?;
    }
    Ok(dir)
}

/// A repository that declares the version where the adopter says it does.
fn detect_at(root: &Path, overrides: &Overrides) -> Result<detect::Detection> {
    detect::detect(root, None, overrides)
}

/// Every version source the generator must recognize.
fn prove_detection() -> Result<()> {
    let workspace = fixture(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)])?;
    let detection = detect_at(workspace.path(), &Overrides::default())?;
    ensure!(
        detection.version.path == "Cargo.toml"
            && detection.version.version == "1.4.2"
            && detection.version.kind.as_str() == "cargo-workspace-version",
        "the workspace version was not read from [workspace.package]"
    );
    ensure!(
        detection.targets.len() == 5,
        "a native Rust workspace must get the five recommended targets, got {:?}",
        detection.targets
    );
    ensure!(
        detection.publishes.contains(&PublishTarget::CratesIo),
        "a publishable member crate must publish to crates.io"
    );

    let single = fixture(&[("Cargo.toml", SINGLE_CRATE)])?;
    let detection = detect_at(single.path(), &Overrides::default())?;
    ensure!(
        detection.version.kind.as_str() == "cargo-package-version"
            && detection.version.version == "0.3.1",
        "a single-crate manifest must be read from [package]"
    );

    let versioned = fixture(&[("Cargo.toml", SINGLE_CRATE), ("VERSION", "0.4.0\n")])?;
    let detection = detect_at(versioned.path(), &Overrides::default())?;
    ensure!(
        detection.alternatives.len() == 1
            && detection.alternatives[0].kind.as_str() == "file-version",
        "a second version-bearing file must be reported, not ignored"
    );
    let overrides = Overrides {
        version_source: Some(detect::parse_version_source("file-version")?),
        ..Overrides::default()
    };
    let detection = detect_at(versioned.path(), &overrides)?;
    ensure!(
        detection.version.path == "VERSION" && detection.version.version == "0.4.0",
        "--version-source must choose the VERSION file"
    );

    let node = fixture(&[("package.json", PACKAGE_JSON)])?;
    let detection = detect_at(node.path(), &Overrides::default())?;
    ensure!(
        detection.ecosystems == vec![Ecosystem::Node]
            && detection.publishes.contains(&PublishTarget::Npm)
            && detection.targets.is_empty(),
        "a Node package must build one artifact and publish to npm"
    );

    let python = fixture(&[
        ("pyproject.toml", "[project]\nname = \"acme\"\n"),
        ("src/acme/__init__.py", PY_INIT),
    ])?;
    let detection = detect_at(python.path(), &Overrides::default())?;
    ensure!(
        detection.version.path == "src/acme/__init__.py"
            && detection.version.kind.as_str() == "python-dunder-version"
            && detection.publishes.contains(&PublishTarget::PyPi),
        "a Python package must be read from its __version__ and publish to PyPI"
    );
    Ok(())
}

/// The rendered artifacts: valid YAML, the detected facts, and no stray identity.
fn prove_rendering() -> Result<()> {
    let workspace = fixture(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)])?;
    let detection = detect_at(workspace.path(), &Overrides::default())?;
    let files = render::plan(workspace.path(), &detection)?;
    let by_path = |wanted: &str| {
        files
            .iter()
            .find(|file| file.path == wanted)
            .map(|file| file.body.clone())
            .unwrap_or_default()
    };

    let release = by_path(".github/workflows/release.yml");
    let parsed: serde_norway::Value = serde_norway::from_str(&release)
        .context("the generated release workflow is not valid YAML")?;
    ensure!(
        parsed
            .get("jobs")
            .is_some_and(|jobs| jobs.get("build").is_some()),
        "the generated release workflow has no build job"
    );
    for target in &detection.targets {
        ensure!(
            release.contains(target),
            "the build matrix lost the {target} target"
        );
    }
    ensure!(
        release.contains("cargo publish --locked"),
        "a crates.io publisher must be generated for a publishable workspace"
    );
    // The reliability chain (#682): registry before Release, consumer before
    // receipt, and no step that tags or merges — those stay human actions.
    ensure!(
        release.contains("Wait until the registry serves the version"),
        "a crates.io publisher must wait for the registry's visibility"
    );
    ensure!(
        release.contains("needs: [build, publish-crates-io]"),
        "the GitHub Release must wait on the crates.io publication and its registry check"
    );
    ensure!(
        release.contains("consumer-check:")
            && release.contains("Add the crate from the registry")
            && release.contains("Download the release assets"),
        "the release must be verified from the consumer side before any receipt"
    );
    ensure!(
        release.contains("release journal record") && release.contains("if: always()"),
        "the preflight journal must be recorded and uploaded even on a red run"
    );
    ensure!(
        release.contains("release/verified/${GITHUB_REF_NAME}")
            && release.contains("needs: [consumer-check]"),
        "the completion receipt must post only after the consumer check"
    );

    let propose = by_path(".github/workflows/auto-release.yml");
    serde_norway::from_str::<serde_norway::Value>(&propose)
        .context("the generated proposal workflow is not valid YAML")?;
    ensure!(
        propose.contains("do-harness release next") && propose.contains("release eligible"),
        "the proposal workflow must call the derivation instead of restating the policy"
    );
    for forbidden in ["git tag", "gh pr merge", "--auto-merge"] {
        ensure!(
            !release.contains(forbidden) && !propose.contains(forbidden),
            "the generated workflows must never {forbidden}: tagging and merging stay human \
             actions"
        );
    }

    let table = by_path("do-harness.toml");
    ensure!(
        table.contains("kind = \"cargo-workspace-version\"") && table.contains("[release]"),
        "the generated [release] table does not declare the detected version source"
    );

    // The identity property: the tool's own repository may appear only on the
    // install line, because that line is what fetches the binary.
    for file in &files {
        for (number, line) in file.body.lines().enumerate() {
            if line.contains(repo_links::MARKER) {
                ensure!(
                    line.contains("install.sh"),
                    "{}:{} names the tool's own repository outside the install line",
                    file.path,
                    number + 1
                );
            }
        }
    }
    Ok(())
}

/// The write rules: never replace an edited file without `--force`, and never
/// rewrite one that already matches.
fn prove_write_rules() -> Result<()> {
    let workspace = fixture(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)])?;
    let options = Options::default();
    let first = scaffold(workspace.path(), &options)?;
    ensure!(
        first
            .files
            .iter()
            .all(|file| file.action.as_str() == "created"),
        "a fresh repository must be created, not skipped: {first:?}"
    );

    let second = scaffold(workspace.path(), &options)?;
    ensure!(
        second
            .files
            .iter()
            .all(|file| file.action.as_str() == "unchanged" || file.action.as_str() == "skipped"),
        "a second run over identical artifacts must change nothing: {second:?}"
    );
    let table = std::fs::read_to_string(workspace.path().join("do-harness.toml"))?;
    ensure!(
        table.matches("[release]").count() == 1,
        "a second run appended the [release] table again:\n{table}"
    );

    let workflow = workspace.path().join(".github/workflows/release.yml");
    std::fs::write(&workflow, "edited by a maintainer\n")
        .context("cannot edit the generated workflow in the self-test fixture")?;
    let third = scaffold(workspace.path(), &options)?;
    let edited = third
        .files
        .iter()
        .find(|file| file.path == ".github/workflows/release.yml")
        .context("the third run lost the release workflow")?;
    ensure!(
        edited.action.as_str() == "skipped" && edited.reason.is_some(),
        "an edited workflow must be skipped with a reason, not overwritten"
    );
    ensure!(
        std::fs::read_to_string(&workflow)? == "edited by a maintainer\n",
        "the skipped workflow was nevertheless rewritten"
    );

    let forced = Options {
        force: true,
        ..Options::default()
    };
    let fourth = scaffold(workspace.path(), &forced)?;
    ensure!(
        fourth
            .files
            .iter()
            .any(|file| file.path == ".github/workflows/release.yml"
                && file.action.as_str() == "overwritten"),
        "--force must replace an edited workflow"
    );

    // A dry run reports the change and writes nothing.
    std::fs::write(&workflow, "edited again\n")?;
    let dry = Options {
        force: true,
        dry_run: true,
        ..Options::default()
    };
    let fifth = scaffold(workspace.path(), &dry)?;
    ensure!(
        fifth.dry_run && std::fs::read_to_string(&workflow)? == "edited again\n",
        "a dry run wrote to the checkout"
    );
    let rendered = fifth.render(crate::report::Format::Text);
    ensure!(
        rendered.contains("would overwrite"),
        "a dry run must report what it would do: {rendered}"
    );
    Ok(())
}

/// The refusal classes: each must fail closed with the facts it found.
fn prove_refusals() -> Result<()> {
    let empty = fixture(&[("README.md", "# nothing to release\n")])?;
    let message = refusal(empty.path())?;
    ensure!(
        message.contains("no supported ecosystem"),
        "an unsupported stack must be refused by name: {message}"
    );

    let versionless = fixture(&[("package.json", "{\n  \"name\": \"acme\"\n}\n")])?;
    let message = refusal(versionless.path())?;
    ensure!(
        message.contains("cannot find a version source"),
        "a repository with no version must be refused by name: {message}"
    );

    let workspace = fixture(&[("Cargo.toml", WORKSPACE), ("crates/app/Cargo.toml", MEMBER)])?;
    let wrong = Overrides {
        version_source: Some(detect::parse_version_source("json-version")?),
        ..Overrides::default()
    };
    let message = match detect_at(workspace.path(), &wrong) {
        Ok(detection) => bail!("--version-source json-version was answered: {detection:?}"),
        Err(error) => format!("{error}"),
    };
    ensure!(
        message.contains("--version-source json-version"),
        "an override the repository cannot satisfy must name itself: {message}"
    );

    let unknown = detect::parse_version_source("cargo-version");
    ensure!(
        unknown.is_err_and(|error| format!("{error}").contains("cargo-workspace-version")),
        "an unknown --version-source must list the accepted spellings"
    );
    let unknown = detect::parse_publish("docker-hub");
    ensure!(
        unknown.is_err_and(|error| format!("{error}").contains("github-release")),
        "an unknown --publish must list the accepted destinations"
    );
    Ok(())
}

/// The refusal message of one scaffold run over `root`.
fn refusal(root: &Path) -> Result<String> {
    match scaffold(root, &Options::default()) {
        Ok(outcome) => bail!("the scaffold answered instead of refusing: {outcome:?}"),
        Err(error) => Ok(format!("{error:#}")),
    }
}
