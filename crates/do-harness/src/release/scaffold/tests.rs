//! Unit proofs for the release scaffold's parts: the version parser, the
//! placeholder renderer, the runner mapping, and detection precedence.
//!
//! The end-to-end rules live in `self_test.rs`, which ships in the binary; these
//! pin the pieces so a regression names the function that changed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::path::Path;

use tempfile::TempDir;

use super::profile::kinds::semver_only;
use super::profile::{self, Artifact, Publish};
use super::render;

fn scratch() -> TempDir {
    tempfile::tempdir().expect("create a scratch repository")
}

fn write(root: &Path, relative: &str, body: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create a directory");
    }
    std::fs::write(&path, body).expect("write a file");
}

fn binary_workspace(root: &Path, version: &str) {
    write(
        root,
        "Cargo.toml",
        &format!(
            "[workspace]\nmembers = [\"crates/app\"]\n\n[workspace.package]\nversion = \"{version}\"\n"
        ),
    );
    write(
        root,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\nversion.workspace = true\n",
    );
    write(root, "crates/app/src/main.rs", "fn main() {}\n");
}

#[test]
fn semver_accepts_a_version_and_refuses_every_other_shape() {
    assert_eq!(semver_only("1.2.3").as_deref(), Some("1.2.3"));
    assert_eq!(semver_only("v1.2.3\n").as_deref(), Some("1.2.3"));
    assert_eq!(semver_only(" 1.2.3-rc.1 ").as_deref(), Some("1.2.3-rc.1"));
    assert_eq!(semver_only("1.2"), None);
    assert_eq!(semver_only("1.2.3.4"), None);
    assert_eq!(semver_only("main"), None);
    assert_eq!(semver_only(""), None);
    assert_eq!(semver_only("1.x.3"), None);
}

#[test]
fn expand_fills_a_known_placeholder_and_names_an_unknown_one() {
    let mut values = BTreeMap::new();
    values.insert("KEY", "value".to_owned());
    assert_eq!(
        render::expand("a: @@KEY@@\n", &values).unwrap(),
        "a: value\n"
    );
    let error = render::expand("a: @@MISSING@@\n", &values).unwrap_err();
    assert!(
        format!("{error:#}").contains("MISSING"),
        "the refusal does not name the placeholder: {error:#}"
    );
}

#[test]
fn expand_leaves_a_github_expression_alone() {
    let values = BTreeMap::new();
    let body = "run: echo ${{ github.ref }}\n";
    assert_eq!(render::expand(body, &values).unwrap(), body);
}

#[test]
fn the_matrix_maps_every_platform_to_its_runner_and_suffix() {
    let repo = scratch();
    binary_workspace(repo.path(), "1.0.0");
    let profile = profile::detect(repo.path(), None).unwrap();
    let workflow = render::render(&profile).unwrap();
    assert!(workflow.contains("os: ubuntu-latest"));
    assert!(workflow.contains("os: macos-latest"));
    assert!(workflow.contains("os: windows-latest"));
    assert!(workflow.contains("ext: \".exe\""));
}

#[test]
fn the_header_names_the_detected_stack() {
    let repo = scratch();
    write(
        repo.path(),
        "Cargo.toml",
        "[package]\nname = \"canvas\"\nversion = \"0.1.0\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n",
    );
    write(repo.path(), "src/lib.rs", "pub fn draw() {}\n");
    write(
        repo.path(),
        "package.json",
        "{\"name\": \"@acme/canvas\", \"version\": \"0.1.0\"}\n",
    );
    let profile = profile::detect(repo.path(), None).unwrap();
    let workflow = render::render(&profile).unwrap();
    assert!(
        workflow.contains("for Rust and WebAssembly and npm projects"),
        "the header does not name the stack"
    );
}

#[test]
fn a_version_file_outranks_a_manifest_and_a_manifest_outranks_nothing() {
    let repo = scratch();
    binary_workspace(repo.path(), "1.0.0");
    write(repo.path(), "VERSION", "3.1.4\n");
    let profile = profile::detect(repo.path(), None).unwrap();
    assert_eq!(profile.version_source.kind(), "version-file");
    assert_eq!(profile.version, "3.1.4");

    std::fs::remove_file(repo.path().join("VERSION")).unwrap();
    let from_manifest = profile::detect(repo.path(), None).unwrap();
    assert_eq!(from_manifest.version_source.kind(), "cargo-workspace");
    assert_eq!(from_manifest.version, "1.0.0");
}

#[test]
fn a_private_npm_package_is_detected_but_not_published() {
    let repo = scratch();
    write(
        repo.path(),
        "Cargo.toml",
        "[package]\nname = \"canvas\"\nversion = \"0.1.0\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n",
    );
    write(repo.path(), "src/lib.rs", "pub fn draw() {}\n");
    write(
        repo.path(),
        "package.json",
        "{\"name\": \"@acme/canvas\", \"private\": true}\n",
    );
    let profile = profile::detect(repo.path(), None).unwrap();
    assert_eq!(profile.artifacts, vec![Artifact::Wasm]);
    assert!(!profile.publishes.contains(&Publish::Npm));
    assert_eq!(profile.npm_package.as_deref(), Some("@acme/canvas"));
}

#[test]
fn workspace_members_supply_the_binaries_and_the_crate_name() {
    let repo = scratch();
    binary_workspace(repo.path(), "1.0.0");
    let profile = profile::detect(repo.path(), None).unwrap();
    assert_eq!(profile.binaries, vec!["app".to_owned()]);
    assert_eq!(profile.crate_name.as_deref(), Some("app"));
    assert!(profile.publishes.contains(&Publish::CratesIo));
    assert_eq!(profile.targets.len(), 5);
}

#[test]
fn a_rendered_workflow_parses_as_yaml_and_keeps_its_jobs() {
    let repo = scratch();
    binary_workspace(repo.path(), "1.0.0");
    let profile = profile::detect(repo.path(), None).unwrap();
    let workflow = render::render(&profile).unwrap();
    let parsed: serde_norway::Value = serde_norway::from_str(&workflow).unwrap();
    let jobs = parsed
        .get("jobs")
        .and_then(|jobs| jobs.as_mapping())
        .expect("the workflow has a jobs mapping");
    let names: Vec<&str> = jobs.keys().filter_map(|key| key.as_str()).collect();
    assert!(names.contains(&"version"), "jobs: {names:?}");
    assert!(names.contains(&"build-native"), "jobs: {names:?}");
    assert!(names.contains(&"release"), "jobs: {names:?}");
    assert!(names.contains(&"publish-crates"), "jobs: {names:?}");
}
