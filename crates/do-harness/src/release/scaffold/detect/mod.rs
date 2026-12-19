//! What the adopting repository is, read from its checkout (#916).
//!
//! A release workflow is only correct for the repository it runs in, so the
//! generator starts from facts rather than a questionnaire: which file owns the
//! version, which ecosystems build artifacts, which build targets those
//! artifacts need, and which registries they are published to. `--version-source`,
//! `--target`, and `--publish` replace any answer, and an ambiguous version
//! source is resolved by a documented precedence while every alternative stays
//! in the report, so a repository that keeps a second copy of the version is
//! visible rather than silently ignored.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::config::release::ReleaseTargetKind;

mod version;
use crate::release::prepare::DeclaredVersion;

/// The native targets this generation recommends for a Rust repository: the
/// same five the harness ships (two static Linux builds, both macOS
/// architectures, one Windows build).
const RUST_NATIVE_TARGETS: [&str; 5] = [
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
];

/// The target a `cdylib` crate is built for.
const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// Directories a nested manifest is looked for in, relative to the root.
const CRATE_PARENTS: [&str; 2] = ["", "crates/"];

/// A language/artifact ecosystem the generated build steps cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Ecosystem {
    /// `Cargo.toml`.
    #[serde(rename = "rust")]
    Rust,
    /// `package.json`.
    #[serde(rename = "node")]
    Node,
    /// `pyproject.toml` or `setup.py`.
    #[serde(rename = "python")]
    Python,
}

impl Ecosystem {
    /// The spelling the report and the runbook use.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Node => "node",
            Self::Python => "python",
        }
    }
}

/// Where a release writes its artifacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PublishTarget {
    /// A `GitHub` Release on the tag.
    #[serde(rename = "github-release")]
    GithubRelease,
    /// `cargo publish`.
    #[serde(rename = "crates-io")]
    CratesIo,
    /// `npm publish`.
    #[serde(rename = "npm")]
    Npm,
    /// `twine upload` to `PyPI`.
    #[serde(rename = "pypi")]
    PyPi,
}

impl PublishTarget {
    /// The spelling the report and `--publish` use.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GithubRelease => "github-release",
            Self::CratesIo => "crates-io",
            Self::Npm => "npm",
            Self::PyPi => "pypi",
        }
    }
}

/// One version-bearing file the generator found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VersionSource {
    /// The `[release]` kind that reads and writes this file.
    #[serde(rename = "kind")]
    pub kind: ReleaseTargetKind,
    /// The repository-relative file the version lives in.
    pub path: String,
    /// The version it carries now.
    pub version: String,
}

impl From<DeclaredVersion> for VersionSource {
    fn from(declared: DeclaredVersion) -> Self {
        Self {
            kind: declared.kind,
            path: declared.path,
            version: declared.version,
        }
    }
}

/// What the caller replaced by hand.
#[derive(Debug, Clone, Default)]
pub struct Overrides {
    /// `--version-source`, as the `[release]` kind spelling.
    pub version_source: Option<ReleaseTargetKind>,
    /// `--target`, replacing the recommended build targets.
    pub targets: Vec<String>,
    /// `--publish`, replacing the detected destinations.
    pub publishes: Vec<PublishTarget>,
}

/// Everything the renderer needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detection {
    /// The version source the workflows and the `[release]` table use.
    pub version: VersionSource,
    /// Other version-bearing files found but not chosen.
    pub alternatives: Vec<VersionSource>,
    /// The ecosystems present, in a fixed order.
    pub ecosystems: Vec<Ecosystem>,
    /// Build targets, ecosystem-specific: Cargo triples, empty when a single
    /// artifact needs no matrix.
    pub targets: Vec<String>,
    /// Where the release publishes.
    pub publishes: Vec<PublishTarget>,
}

/// Reads the checkout under `root`, honouring the caller's replacements.
///
/// # Errors
///
/// Refuses a checkout with no supported ecosystem, one with no recognizable
/// version source, and a `--version-source` or `--publish` value the repository
/// does not carry — each naming what was found instead.
pub fn detect(
    root: &Path,
    declared: Option<&DeclaredVersion>,
    overrides: &Overrides,
) -> Result<Detection> {
    let ecosystems = ecosystems(root);
    ensure!(
        !ecosystems.is_empty(),
        "no supported ecosystem detected under {}: the generator renders build steps for a \
         Cargo.toml, a package.json, or a pyproject.toml; declare the release steps by hand for \
         any other stack",
        root.display()
    );

    let found = version::candidates(root, &ecosystems)?;
    let version = match overrides.version_source {
        Some(kind) => found
            .iter()
            .find(|candidate| candidate.kind == kind)
            .cloned()
            .with_context(|| {
                format!(
                    "--version-source {}: the checkout declares no such source (found: {})",
                    kind.as_str(),
                    names(&found)
                )
            })?,
        None => match declared {
            Some(declared) => VersionSource::from(declared.clone()),
            None => found.first().cloned().with_context(|| {
                format!(
                    "cannot find a version source under {}: expected a version in Cargo.toml, a \
                     VERSION file, a package.json, or a Python __version__; pass \
                     --version-source to name one",
                    root.display()
                )
            })?,
        },
    };
    let alternatives = found
        .iter()
        .filter(|candidate| **candidate != version)
        .cloned()
        .collect();

    let targets = if overrides.targets.is_empty() {
        build_targets(root, &ecosystems)
    } else {
        overrides.targets.clone()
    };
    let publishes = if overrides.publishes.is_empty() {
        publish_targets(root, &ecosystems)
    } else {
        overrides.publishes.clone()
    };
    ensure!(
        !publishes.is_empty(),
        "the scaffold has no publish destination: pass --publish github-release, or the registry \
         this repository publishes to"
    );

    Ok(Detection {
        version,
        alternatives,
        ecosystems,
        targets,
        publishes,
    })
}

/// The kind spellings found, for a diagnostic.
fn names(found: &[VersionSource]) -> String {
    if found.is_empty() {
        return "none".to_owned();
    }
    found
        .iter()
        .map(|candidate| format!("{} ({})", candidate.kind.as_str(), candidate.path))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The ecosystems present, in a fixed order so the report is stable.
fn ecosystems(root: &Path) -> Vec<Ecosystem> {
    let mut found = Vec::new();
    if root.join("Cargo.toml").is_file() {
        found.push(Ecosystem::Rust);
    }
    if root.join("package.json").is_file() {
        found.push(Ecosystem::Node);
    }
    if root.join("pyproject.toml").is_file() || root.join("setup.py").is_file() {
        found.push(Ecosystem::Python);
    }
    found
}

/// The Cargo manifests this generation reads: the root one and one level of
/// member crates.
fn manifests(root: &Path) -> Vec<toml::Value> {
    let mut bodies = Vec::new();
    let mut paths = vec![root.join("Cargo.toml")];
    for parent in CRATE_PARENTS {
        for name in
            version::subdirectory_names(&root.join(if parent.is_empty() { "." } else { parent }))
        {
            let candidate = root.join(format!("{parent}{name}/Cargo.toml"));
            if candidate.is_file() {
                paths.push(candidate);
            }
        }
    }
    for path in paths {
        let Ok(body) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(parsed) = toml::from_str::<toml::Value>(&body) else {
            continue;
        };
        bodies.push(parsed);
    }
    bodies
}

/// The build targets the ecosystems need, or none when one artifact suffices.
fn build_targets(root: &Path, ecosystems: &[Ecosystem]) -> Vec<String> {
    if !ecosystems.contains(&Ecosystem::Rust) {
        return Vec::new();
    }
    if builds_wasm(root) {
        return vec![WASM_TARGET.to_owned()];
    }
    RUST_NATIVE_TARGETS
        .iter()
        .map(|target| (*target).to_owned())
        .collect()
}

/// Whether any Cargo manifest declares a `cdylib`, the WASM crate shape.
fn builds_wasm(root: &Path) -> bool {
    manifests(root).iter().any(|parsed| {
        parsed
            .get("lib")
            .and_then(|lib| lib.get("crate-type"))
            .and_then(toml::Value::as_array)
            .is_some_and(|types| {
                types
                    .iter()
                    .filter_map(toml::Value::as_str)
                    .any(|kind| kind == "cdylib")
            })
    })
}

/// Where the release publishes, from the manifests present.
fn publish_targets(root: &Path, ecosystems: &[Ecosystem]) -> Vec<PublishTarget> {
    let mut found = vec![PublishTarget::GithubRelease];
    if ecosystems.contains(&Ecosystem::Rust) && publishes_to_crates_io(root) {
        found.push(PublishTarget::CratesIo);
    }
    if ecosystems.contains(&Ecosystem::Node) && npm_publishable(root) {
        found.push(PublishTarget::Npm);
    }
    if ecosystems.contains(&Ecosystem::Python) {
        found.push(PublishTarget::PyPi);
    }
    found
}

/// Whether any Cargo manifest holds a publishable package.
fn publishes_to_crates_io(root: &Path) -> bool {
    manifests(root).iter().any(|parsed| {
        parsed
            .get("package")
            .is_some_and(|package| !opts_out_of_publishing(package))
    })
}

/// Whether a `[package]` table opts out of publishing.
fn opts_out_of_publishing(package: &toml::Value) -> bool {
    match package.get("publish") {
        Some(toml::Value::Boolean(publish)) => !publish,
        Some(toml::Value::Array(registries)) => registries.is_empty(),
        _ => false,
    }
}

/// Whether `package.json` is a publishable package.
fn npm_publishable(root: &Path) -> bool {
    let Ok(body) = std::fs::read_to_string(root.join("package.json")) else {
        return false;
    };
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&body) else {
        return false;
    };
    !parsed
        .get("private")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

/// Reads `--version-source`, refusing a spelling no kind has.
///
/// # Errors
///
/// Returns the accepted `[release]` kind spellings.
pub fn parse_version_source(text: &str) -> Result<ReleaseTargetKind> {
    for kind in [
        ReleaseTargetKind::CargoWorkspace,
        ReleaseTargetKind::CargoPackage,
        ReleaseTargetKind::FileVersion,
        ReleaseTargetKind::JsonField,
        ReleaseTargetKind::PythonDunder,
    ] {
        if kind.as_str() == text {
            return Ok(kind);
        }
    }
    bail!(
        "--version-source must be one of cargo-workspace-version, cargo-package-version, \
         file-version, json-version, python-dunder-version (got '{text}')"
    )
}

/// Reads `--publish`, refusing a destination the renderer cannot write.
///
/// # Errors
///
/// Returns the accepted destination names.
pub fn parse_publish(text: &str) -> Result<PublishTarget> {
    for target in [
        PublishTarget::GithubRelease,
        PublishTarget::CratesIo,
        PublishTarget::Npm,
        PublishTarget::PyPi,
    ] {
        if target.as_str() == text {
            return Ok(target);
        }
    }
    bail!("--publish must be one of github-release, crates-io, npm, pypi (got '{text}')")
}
