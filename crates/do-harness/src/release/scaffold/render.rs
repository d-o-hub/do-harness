//! Rendering a workflow from a detected profile, and the refusals that keep it
//! honest.
//!
//! Templates are `include_str!` fragments carrying `@@KEY@@` placeholders. The
//! delimiter is not `{{` on purpose: a workflow is full of `GitHub` expressions such
//! as `${{ github.token }}`, and a renderer that mistook one for its own
//! placeholder would either mangle the expression or pass it through as a silently
//! unfilled field. `@@KEY@@` cannot collide with YAML or with a `GitHub` expression,
//! so the only `@@` on the output side is the one the renderer put there.
//!
//! Two refusals do the real work. A placeholder the profile cannot fill fails the
//! render instead of shipping a `@@…@@` an adopter would have to find; and the
//! finished text must parse as YAML, so composition cannot emit a workflow that
//! only looks assembled.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use anyhow::{Context, Result, ensure};

use super::profile::{Artifact, Profile, Publish, VersionSource};

const WORKFLOW: &str = include_str!("../../../templates/release/workflow.tmpl");
const VERSION_CARGO: &str = include_str!("../../../templates/release/version-cargo.tmpl");
const VERSION_FILE: &str = include_str!("../../../templates/release/version-file.tmpl");
const VERSION_JSON: &str = include_str!("../../../templates/release/version-json.tmpl");
const BUILD_NATIVE: &str = include_str!("../../../templates/release/build-native.tmpl");
const BUILD_WASM: &str = include_str!("../../../templates/release/build-wasm.tmpl");
const PUBLISH_GITHUB: &str = include_str!("../../../templates/release/publish-github.tmpl");
const PUBLISH_CRATES: &str = include_str!("../../../templates/release/publish-crates.tmpl");
const PUBLISH_NPM: &str = include_str!("../../../templates/release/publish-npm.tmpl");

/// The placeholder delimiter.
const DELIMITER: &str = "@@";

/// Indentation one matrix entry needs under `include:`.
const MATRIX_INDENT: &str = "          ";

/// Renders the workflow `profile` calls for.
///
/// # Errors
///
/// Returns an error when a fragment names a placeholder the profile does not
/// fill, when a publish destination is selected without the value its job needs,
/// and when the composed text is not valid YAML.
pub(super) fn render(profile: &Profile) -> Result<String> {
    let values = values(profile)?;
    let mut fragments: Vec<&str> = vec![WORKFLOW, version_fragment(profile)];
    if profile.artifacts.contains(&Artifact::Native) {
        fragments.push(BUILD_NATIVE);
    }
    if profile.artifacts.contains(&Artifact::Wasm) {
        fragments.push(BUILD_WASM);
    }
    fragments.push(PUBLISH_GITHUB);
    if profile.publishes.contains(&Publish::CratesIo) {
        fragments.push(PUBLISH_CRATES);
    }
    if profile.publishes.contains(&Publish::Npm) {
        fragments.push(PUBLISH_NPM);
    }
    let mut out = String::new();
    for fragment in fragments {
        out.push_str(&expand(fragment, &values)?);
    }
    serde_norway::from_str::<serde_norway::Value>(&out)
        .context("the rendered workflow is not valid YAML")?;
    Ok(out)
}

/// The step shape that reads this profile's version source.
fn version_fragment(profile: &Profile) -> &'static str {
    match profile.version_source {
        VersionSource::CargoWorkspace { .. } | VersionSource::CargoPackage { .. } => VERSION_CARGO,
        VersionSource::VersionFile { .. } => VERSION_FILE,
        VersionSource::PackageJson { .. } => VERSION_JSON,
    }
}

/// Every value the selected fragments need, keyed by placeholder name.
fn values(profile: &Profile) -> Result<BTreeMap<&'static str, String>> {
    let mut values = BTreeMap::new();
    values.insert("VERSION_PATH", profile.version_source.path().to_owned());
    values.insert("TARGETS", target_matrix(&profile.targets));
    values.insert("BINARY_NAMES", profile.binaries.join(" "));
    values.insert("TOOLCHAIN", profile.toolchain.clone());
    values.insert("RELEASE_NEEDS", release_needs(profile)?);
    values.insert("NODE_VERSION", profile.node_version.clone());
    values.insert("NPM_DIR", profile.npm_dir.clone().unwrap_or_default());
    values.insert("REPOSITORY_KIND", repository_kind(profile));
    if profile.publishes.contains(&Publish::CratesIo) {
        values.insert(
            "CRATE",
            profile
                .crate_name
                .clone()
                .context("a crates.io publish job needs a crate name")?,
        );
    }
    if profile.publishes.contains(&Publish::Npm) {
        values.insert(
            "NPM_PACKAGE",
            profile
                .npm_package
                .clone()
                .context("an npm publish job needs a package name")?,
        );
    }
    Ok(values)
}

/// Replaces every placeholder in `fragment`, refusing an unfilled one.
///
/// # Errors
///
/// Returns an error naming each placeholder the profile could not fill, so the
/// report says which fact is missing rather than pointing at a line number in a
/// half-rendered file.
pub(super) fn expand(fragment: &str, values: &BTreeMap<&str, String>) -> Result<String> {
    let mut out = String::with_capacity(fragment.len());
    let mut rest = fragment;
    let mut missing: Vec<String> = Vec::new();
    while let Some(start) = rest.find(DELIMITER) {
        out.push_str(&rest[..start]);
        let tail = &rest[start + DELIMITER.len()..];
        let Some(end) = tail.find(DELIMITER) else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let key = &tail[..end];
        if let Some(value) = values.get(key) {
            out.push_str(value);
        } else {
            missing.push(key.to_owned());
            out.push_str(&rest[start..start + DELIMITER.len() + end + DELIMITER.len()]);
        }
        rest = &tail[end + DELIMITER.len()..];
    }
    out.push_str(rest);
    ensure!(
        missing.is_empty(),
        "the profile fills no value for placeholder(s): {}",
        missing.join(", ")
    );
    Ok(out)
}

/// The `include:` entries of the native build matrix.
fn target_matrix(targets: &[String]) -> String {
    let mut out = String::new();
    for target in targets {
        let _ = writeln!(
            out,
            "{MATRIX_INDENT}- target: {target}\n{MATRIX_INDENT}  os: {os}\n\
             {MATRIX_INDENT}  ext: \"{ext}\"",
            os = runner(target),
            ext = extension(target)
        );
    }
    out
}

/// The runner a target triple builds on.
fn runner(target: &str) -> &'static str {
    if target.contains("windows") {
        "windows-latest"
    } else if target.contains("apple-darwin") {
        "macos-latest"
    } else {
        "ubuntu-latest"
    }
}

/// The executable suffix a target triple produces.
fn extension(target: &str) -> &'static str {
    if target.contains("windows") {
        ".exe"
    } else {
        ""
    }
}

/// The builds the release job waits for.
fn release_needs(profile: &Profile) -> Result<String> {
    let mut needs = Vec::new();
    if profile.artifacts.contains(&Artifact::Native) {
        needs.push("build-native");
    }
    if profile.artifacts.contains(&Artifact::Wasm) {
        needs.push("build-wasm");
    }
    ensure!(
        !needs.is_empty(),
        "a release job needs at least one build to depend on"
    );
    Ok(needs.join(", "))
}

/// A short description of the project the header names.
fn repository_kind(profile: &Profile) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if profile.artifacts.contains(&Artifact::Native) || profile.crate_name.is_some() {
        parts.push("Rust");
    }
    if profile.artifacts.contains(&Artifact::Wasm) {
        parts.push("WebAssembly");
    }
    if profile.npm_package.is_some() {
        parts.push("npm");
    }
    if parts.is_empty() {
        parts.push("this");
    }
    parts.join(" and ")
}
