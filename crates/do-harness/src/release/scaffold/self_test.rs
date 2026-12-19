//! Hermetic can-fail proofs for `release scaffold` (#916).
//!
//! An adopter runs `do-harness release scaffold --self-test` in *their* checkout
//! to prove the generator answered a repository like theirs. Nothing here touches
//! the network or the caller's tree: every repository is a scratch one under the
//! system temporary directory, built file by file, so a proof states exactly the
//! shapes it pins.
//!
//! Each proof asserts both directions where the rule has one — the workflow the
//! profile must render, and the refusal the generator must give when a fact is
//! missing. A control that only asserts acceptance cannot fail when the rule
//! disappears.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use tempfile::TempDir;

use crate::output;

use super::profile::{self, Artifact, Publish};
use super::render;
use super::{Written, write_workflow};

/// Runs every proof, printing one line per rule it pins.
///
/// # Errors
///
/// Returns an error naming the proof that failed. A proof that cannot run is also
/// an error: this control never reports green for work it did not do.
pub(super) fn run() -> Result<usize> {
    let mut passed = 0;
    for (label, result) in proofs() {
        result.with_context(|| format!("self-test: {label}"))?;
        output::out(format!("ok   {label}"));
        passed += 1;
    }
    output::out(format!("release scaffold self-test OK: {passed} proofs"));
    Ok(passed)
}

/// One proof per documented rule.
type Proof = (&'static str, Result<()>);

fn proofs() -> Vec<Proof> {
    vec![
        (
            "a Cargo workspace renders its workspace version source",
            workspace_source(),
        ),
        (
            "a VERSION file outranks the manifest that also declares one",
            version_file_wins(),
        ),
        (
            "a wasm library scaffolds a wasm build and no native matrix",
            wasm_only(),
        ),
        (
            "an npm package adds a publish job, and a private one adds none",
            npm_publish(),
        ),
        (
            "a repository with no version source is refused, naming what was sought",
            no_version_source(),
        ),
        (
            "a repository with no build artifact is refused",
            no_artifact(),
        ),
        (
            "the same profile renders the same bytes, pinned and repository-agnostic",
            deterministic_and_pinned(),
        ),
        (
            "several publishable packages leave the crates.io job to the operator",
            several_publishable(),
        ),
        (
            "a file the generator did not produce is never overwritten",
            refuses_to_overwrite(),
        ),
        (
            "the renderer refuses a placeholder the profile cannot fill",
            unfilled_placeholder(),
        ),
    ]
}

/// A scratch repository directory.
fn scratch() -> Result<TempDir> {
    tempfile::tempdir().context("failed to create the self-test workspace")
}

/// Writes one file into a scratch repository, creating its directory.
fn write(root: &Path, relative: &str, body: &str) -> Result<()> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    std::fs::write(&path, body).with_context(|| format!("failed to write {}", path.display()))
}

/// A workspace whose members inherit `[workspace.package] version`.
fn workspace_repo(version: &str) -> Result<TempDir> {
    let repo = scratch()?;
    let root = repo.path();
    write(
        root,
        "Cargo.toml",
        &format!(
            "[workspace]\nmembers = [\"crates/app\"]\n\n[workspace.package]\nversion = \"{version}\"\n"
        ),
    )?;
    write(
        root,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\nversion.workspace = true\n",
    )?;
    write(root, "crates/app/src/main.rs", "fn main() {}\n")?;
    Ok(repo)
}

/// A wasm library repository.
fn wasm_repo(version: &str) -> Result<TempDir> {
    let repo = scratch()?;
    let root = repo.path();
    write(
        root,
        "Cargo.toml",
        &format!(
            "[package]\nname = \"canvas\"\nversion = \"{version}\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n"
        ),
    )?;
    write(root, "src/lib.rs", "pub fn draw() {}\n")?;
    Ok(repo)
}

fn workspace_source() -> Result<()> {
    let repo = workspace_repo("1.2.3")?;
    let profile = profile::detect(repo.path(), None)?;
    ensure!(
        profile.version_source.kind() == "cargo-workspace",
        "detected the version source as {}",
        profile.version_source.kind()
    );
    ensure!(
        profile.version == "1.2.3",
        "detected version {}",
        profile.version
    );
    ensure!(
        profile.artifacts == vec![Artifact::Native],
        "detected artifacts {:?}",
        profile.artifacts
    );
    ensure!(
        profile.binaries == vec!["app".to_owned()],
        "detected binaries {:?}",
        profile.binaries
    );
    let workflow = render::render(&profile)?;
    ensure!(
        workflow.contains("cargo metadata"),
        "the version step does not read the manifest"
    );
    ensure!(
        workflow.contains("build-native"),
        "no native build job was rendered"
    );
    ensure!(
        !workflow.contains("publish-npm"),
        "an npm job appeared without an npm package"
    );
    Ok(())
}

fn version_file_wins() -> Result<()> {
    let repo = workspace_repo("1.0.0")?;
    write(repo.path(), "VERSION", "2.0.0\n")?;
    let profile = profile::detect(repo.path(), None)?;
    ensure!(
        profile.version_source.kind() == "version-file",
        "detected the version source as {}",
        profile.version_source.kind()
    );
    ensure!(
        profile.version == "2.0.0",
        "detected version {}, so the manifest won",
        profile.version
    );
    let workflow = render::render(&profile)?;
    ensure!(
        workflow.contains("tr -d"),
        "the version step does not read the VERSION file"
    );
    ensure!(
        !workflow.contains("cargo metadata"),
        "the version step still reads the manifest"
    );
    Ok(())
}

fn wasm_only() -> Result<()> {
    let repo = wasm_repo("0.1.0")?;
    let profile = profile::detect(repo.path(), None)?;
    ensure!(
        profile.artifacts == vec![Artifact::Wasm],
        "detected artifacts {:?}",
        profile.artifacts
    );
    let workflow = render::render(&profile)?;
    ensure!(
        workflow.contains("wasm-pack"),
        "no wasm build job was rendered"
    );
    ensure!(
        !workflow.contains("build-native"),
        "a native build appeared for a wasm-only repository"
    );
    ensure!(
        workflow.contains("needs: [version, build-wasm]"),
        "the release job does not wait for the wasm build"
    );
    Ok(())
}

fn npm_publish() -> Result<()> {
    let repo = wasm_repo("0.1.0")?;
    write(
        repo.path(),
        "package.json",
        "{\"name\": \"@acme/canvas\", \"version\": \"0.1.0\"}\n",
    )?;
    let profile = profile::detect(repo.path(), None)?;
    ensure!(
        profile.publishes.contains(&Publish::Npm),
        "an npm publish was not detected: {:?}",
        profile.publishes
    );
    ensure!(
        profile.npm_package.as_deref() == Some("@acme/canvas"),
        "detected the npm package as {:?}",
        profile.npm_package
    );
    let workflow = render::render(&profile)?;
    ensure!(workflow.contains("publish-npm"), "no npm publish job");
    ensure!(
        workflow.contains("@acme/canvas"),
        "the npm job does not name the package"
    );

    write(
        repo.path(),
        "package.json",
        "{\"name\": \"@acme/private\", \"private\": true}\n",
    )?;
    let private = profile::detect(repo.path(), None)?;
    ensure!(
        !private.publishes.contains(&Publish::Npm),
        "a private package was scaffolded as published"
    );
    Ok(())
}

fn no_version_source() -> Result<()> {
    let repo = scratch()?;
    write(
        repo.path(),
        "Cargo.toml",
        "[package]\nname = \"nameless\"\n",
    )?;
    write(repo.path(), "src/main.rs", "fn main() {}\n")?;
    let error = match profile::detect(repo.path(), None) {
        Ok(profile) => bail!(
            "a repository with no version was scaffolded from {}",
            profile.version_source.path()
        ),
        Err(error) => format!("{error:#}"),
    };
    for expected in ["VERSION", "Cargo.toml", "package.json"] {
        ensure!(
            error.contains(expected),
            "the refusal does not name {expected}: {error}"
        );
    }
    Ok(())
}

fn no_artifact() -> Result<()> {
    let repo = scratch()?;
    write(
        repo.path(),
        "Cargo.toml",
        "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"1.0.0\"\n",
    )?;
    let error = match profile::detect(repo.path(), None) {
        Ok(_) => bail!("a repository with no build artifact was scaffolded"),
        Err(error) => format!("{error:#}"),
    };
    ensure!(
        error.contains("no build artifact"),
        "the refusal does not name the missing artifact: {error}"
    );
    Ok(())
}

fn deterministic_and_pinned() -> Result<()> {
    let repo = workspace_repo("1.0.0")?;
    let profile = profile::detect(repo.path(), None)?;
    let first = render::render(&profile)?;
    let second = render::render(&profile)?;
    ensure!(first == second, "two renders of one profile differ");
    ensure!(
        !first.contains("@@"),
        "a placeholder survived into the rendered workflow"
    );
    ensure!(
        !first.contains("d-o-hub"),
        "the rendered workflow names this project's repository"
    );
    for line in first.lines() {
        let Some(reference) = line.trim().strip_prefix("- uses: ") else {
            continue;
        };
        let Some((_, revision)) = reference.split_once('@') else {
            bail!("an action reference carries no revision: {reference}");
        };
        ensure!(
            revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "an action is not pinned to a full commit SHA: {reference}"
        );
    }
    Ok(())
}

fn several_publishable() -> Result<()> {
    let repo = scratch()?;
    let root = repo.path();
    write(
        root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/app\", \"crates/util\"]\n\n\
         [workspace.package]\nversion = \"1.0.0\"\n",
    )?;
    write(
        root,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\nversion.workspace = true\n",
    )?;
    write(root, "crates/app/src/main.rs", "fn main() {}\n")?;
    write(
        root,
        "crates/util/Cargo.toml",
        "[package]\nname = \"util\"\nversion.workspace = true\n",
    )?;
    write(root, "crates/util/src/lib.rs", "pub fn util() {}\n")?;

    let profile = profile::detect(root, None)?;
    ensure!(
        profile.publishable_packages == 2,
        "counted {} publishable packages",
        profile.publishable_packages
    );
    ensure!(
        !profile.publishes.contains(&Publish::CratesIo),
        "a crates.io publish was scaffolded without naming a crate"
    );
    let workflow = render::render(&profile)?;
    ensure!(
        !workflow.contains("publish-crates"),
        "a crates.io publish job appeared for an ambiguous workspace"
    );

    let named = profile::detect(root, Some("app"))?;
    ensure!(
        named.publishes.contains(&Publish::CratesIo),
        "naming a crate did not select the crates.io publish"
    );
    let named_workflow = render::render(&named)?;
    ensure!(
        named_workflow.contains("cargo publish -p app"),
        "the publish job does not name the selected crate"
    );
    Ok(())
}

fn refuses_to_overwrite() -> Result<()> {
    let repo = workspace_repo("1.0.0")?;
    let root = repo.path();
    let profile = profile::detect(root, None)?;
    let workflow = render::render(&profile)?;
    let out = Path::new(".github/workflows/release.yml");
    ensure!(
        write_workflow(root, out, &workflow, false)? == Written::Wrote,
        "the first write reported nothing written"
    );
    ensure!(
        write_workflow(root, out, &workflow, false)? == Written::Unchanged,
        "an identical write was not reported as already current"
    );
    write(root, ".github/workflows/release.yml", "edited by hand\n")?;
    let error = match write_workflow(root, out, &workflow, false) {
        Ok(_) => bail!("the generator replaced a file it did not produce"),
        Err(error) => format!("{error:#}"),
    };
    ensure!(
        error.contains("--force"),
        "the refusal does not name the escape hatch: {error}"
    );
    ensure!(
        std::fs::read_to_string(root.join(out))?.contains("edited by hand"),
        "the refused write still changed the file"
    );
    ensure!(
        write_workflow(root, out, &workflow, true)? == Written::Wrote,
        "--force did not replace the file"
    );
    ensure!(
        std::fs::read_to_string(root.join(out))? == workflow,
        "the forced write did not land the rendered workflow"
    );
    Ok(())
}

fn unfilled_placeholder() -> Result<()> {
    let values: BTreeMap<&str, String> = BTreeMap::new();
    let error = match render::expand("name: @@MISSING@@\n", &values) {
        Ok(rendered) => bail!("an unfilled placeholder rendered as {rendered}"),
        Err(error) => format!("{error:#}"),
    };
    ensure!(
        error.contains("MISSING"),
        "the refusal does not name the placeholder: {error}"
    );
    let mut filled = BTreeMap::new();
    filled.insert("MISSING", "value".to_owned());
    ensure!(
        render::expand("name: @@MISSING@@\n", &filled)? == "name: value\n",
        "a filled placeholder did not render"
    );
    Ok(())
}
