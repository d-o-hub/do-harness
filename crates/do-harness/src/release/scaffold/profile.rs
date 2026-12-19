//! What a target repository's release facts are, detected from its files.
//!
//! The generator this module feeds is the answer to #916: an adopter's release
//! workflow carries *that* repository's version source, build artifacts and
//! publish destinations, so copying this project's workflow is never the starting
//! point. Detection therefore reads the adopter's manifests rather than assuming
//! a layout, and refuses — never guesses — when a fact it must render is absent.
//!
//! Precedence is a policy decision, and it is stated once here: a `VERSION` file
//! outranks a manifest because a repository that keeps one short file as its
//! single source of truth has already decided, then `Cargo.toml` (workspace
//! `package` table, then the root `package` table), then `package.json`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

pub(super) mod kinds;

pub(super) use kinds::{Artifact, Publish, VersionSource};

/// The file a repository may keep its version in.
const VERSION_FILE: &str = "VERSION";

/// The Rust manifest, relative to the repository root.
const CARGO_MANIFEST: &str = "Cargo.toml";

/// The npm manifest, relative to the repository root.
const NPM_MANIFEST: &str = "package.json";

/// The Node LTS line a scaffolded npm job runs on.
const NODE_VERSION: &str = "22";

/// The target triples a native build covers by default.
///
/// Deliberately a fixed, documented set rather than a guess from the checkout:
/// what an adopter ships is a product decision, and a wrong guess is a workflow
/// that silently stops publishing a platform. The generated header says the list
/// is editable.
const DEFAULT_TARGETS: [&str; 5] = [
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
];

/// Every place a version is looked for, in one message.
const SEARCHED: &str =
    "a VERSION file, Cargo.toml (workspace `package` then root `package`), and package.json";

/// One package a manifest declares, and what it can be built or published as.
#[derive(Debug, Clone)]
struct Package {
    /// The package name.
    name: String,
    /// The version the package itself declares, if any.
    version: Option<String>,
    /// Whether `cargo publish` would deliver it (`publish` is not `false`).
    publishable: bool,
    /// The binary names the package produces.
    binaries: Vec<String>,
}

/// What the Cargo manifests of one repository say.
#[derive(Debug, Default)]
struct CargoFacts {
    /// `[workspace.package] version`, when the root declares one.
    workspace_version: Option<String>,
    /// The root package first, then every member in sorted order.
    packages: Vec<Package>,
    /// Whether any manifest is a `cdylib` or depends on `wasm-bindgen`.
    wasm: bool,
}

impl CargoFacts {
    /// Every binary the repository builds, deduplicated and sorted.
    fn binaries(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .packages
            .iter()
            .flat_map(|package| package.binaries.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// The packages `cargo publish` could deliver.
    fn publishable(&self) -> Vec<&Package> {
        self.packages
            .iter()
            .filter(|package| package.publishable)
            .collect()
    }
}

/// What npm says, when the repository ships a package.
#[derive(Debug)]
struct NpmFacts {
    /// The package name.
    name: String,
    /// The declared version, if any.
    version: Option<String>,
    /// Whether `private` marks the package as unpublished.
    private: bool,
}

/// A detected release profile: the facts a workflow is rendered from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Profile {
    /// Where the version comes from.
    pub(super) version_source: VersionSource,
    /// The version currently declared there.
    pub(super) version: String,
    /// What the workflow builds.
    pub(super) artifacts: Vec<Artifact>,
    /// Where the release is delivered.
    pub(super) publishes: Vec<Publish>,
    /// The binaries the native build produces.
    pub(super) binaries: Vec<String>,
    /// The crate a crates.io publish job names, when exactly one is meant.
    pub(super) crate_name: Option<String>,
    /// How many packages `cargo publish` could deliver.
    pub(super) publishable_packages: usize,
    /// The npm package name, when one is detected.
    pub(super) npm_package: Option<String>,
    /// The directory `package.json` lives in, relative to the repository root.
    pub(super) npm_dir: Option<String>,
    /// The target triples the native build covers.
    pub(super) targets: Vec<String>,
    /// The Rust channel the workflow pins, from `rust-toolchain.toml` when one is
    /// declared.
    pub(super) toolchain: String,
    /// The Node version line the npm job pins.
    pub(super) node_version: String,
}

/// Detects the release profile of the repository at `root`.
///
/// # Errors
///
/// Returns an error naming what it looked for when no version source exists, when
/// a manifest it must read is unparseable, and when the repository declares no
/// build artifact at all. It never fills a missing fact with a default.
pub(super) fn detect(root: &Path, crate_name: Option<&str>) -> Result<Profile> {
    let cargo = cargo_facts(root)?;
    let npm = npm_facts(root)?;
    let version_source = version_source(root, cargo.as_ref(), npm.as_ref())?;
    let version = version_of(root, &version_source)?;

    let binaries = cargo.as_ref().map(CargoFacts::binaries).unwrap_or_default();
    let mut artifacts = Vec::new();
    if !binaries.is_empty() {
        artifacts.push(Artifact::Native);
    }
    if cargo.as_ref().is_some_and(|facts| facts.wasm) {
        artifacts.push(Artifact::Wasm);
    }
    ensure!(
        !artifacts.is_empty(),
        "no build artifact detected: {root} declares no binary (a `[[bin]]` entry, \
         `src/main.rs` or `src/bin/`) and no wasm library (a `cdylib` crate type or a \
         `wasm-bindgen` dependency)",
        root = root.display()
    );

    let publishable = cargo
        .as_ref()
        .map(CargoFacts::publishable)
        .unwrap_or_default();
    let crate_name = match crate_name {
        Some(named) => Some(named.to_owned()),
        None if publishable.len() == 1 => Some(publishable[0].name.clone()),
        None => None,
    };
    let mut publishes = vec![Publish::GithubRelease];
    if crate_name.is_some() {
        publishes.push(Publish::CratesIo);
    }
    if npm.as_ref().is_some_and(|facts| !facts.private) {
        publishes.push(Publish::Npm);
    }

    Ok(Profile {
        version_source,
        version,
        artifacts,
        publishes,
        binaries,
        crate_name,
        publishable_packages: publishable.len(),
        npm_package: npm.as_ref().map(|facts| facts.name.clone()),
        npm_dir: npm.as_ref().map(|_| String::new()),
        targets: DEFAULT_TARGETS
            .iter()
            .map(|target| (*target).to_owned())
            .collect(),
        toolchain: toolchain(root),
        node_version: NODE_VERSION.to_owned(),
    })
}

/// The version source the repository declares, in the precedence this module
/// documents.
fn version_source(
    root: &Path,
    cargo: Option<&CargoFacts>,
    npm: Option<&NpmFacts>,
) -> Result<VersionSource> {
    if root.join(VERSION_FILE).is_file() {
        return Ok(VersionSource::VersionFile {
            path: VERSION_FILE.to_owned(),
        });
    }
    if let Some(facts) = cargo {
        if facts.workspace_version.is_some() {
            return Ok(VersionSource::CargoWorkspace {
                path: CARGO_MANIFEST.to_owned(),
            });
        }
        if let Some(package) = facts.packages.first() {
            if package.version.is_some() {
                return Ok(VersionSource::CargoPackage {
                    path: CARGO_MANIFEST.to_owned(),
                });
            }
        }
    }
    if npm.is_some_and(|facts| facts.version.is_some()) {
        return Ok(VersionSource::PackageJson {
            path: NPM_MANIFEST.to_owned(),
        });
    }
    bail!("no version source detected: looked for {SEARCHED}");
}

/// The version currently declared by `source`, validated as a version.
fn version_of(root: &Path, source: &VersionSource) -> Result<String> {
    let raw = match source {
        VersionSource::VersionFile { path } => read(root, path)?,
        VersionSource::CargoWorkspace { .. } | VersionSource::CargoPackage { .. } => {
            let facts = cargo_facts(root)?.context("the manifest disappeared between reads")?;
            facts
                .workspace_version
                .clone()
                .or_else(|| {
                    facts
                        .packages
                        .first()
                        .and_then(|package| package.version.clone())
                })
                .context("the manifest declares no version")?
        }
        VersionSource::PackageJson { .. } => npm_facts(root)?
            .and_then(|facts| facts.version)
            .context("package.json declares no version")?,
    };
    kinds::semver_only(&raw).with_context(|| {
        format!(
            "{} does not hold MAJOR.MINOR.PATCH: '{}'",
            source.path(),
            raw.trim()
        )
    })
}

/// Reads one of the repository's own files.
fn read(root: &Path, relative: &str) -> Result<String> {
    let path = root.join(relative);
    std::fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))
}

/// Parses a manifest body, naming the file when it will not parse.
fn parse_manifest(text: &str, path: &Path) -> Result<toml::Value> {
    toml::from_str::<toml::Value>(text)
        .with_context(|| format!("{} is not valid TOML", path.display()))
}

/// Collects the Cargo manifests of the repository at `root`.
fn cargo_facts(root: &Path) -> Result<Option<CargoFacts>> {
    let manifest = root.join(CARGO_MANIFEST);
    if !manifest.is_file() {
        return Ok(None);
    }
    let text = read(root, CARGO_MANIFEST)?;
    let value = parse_manifest(&text, &manifest)?;
    let mut facts = CargoFacts {
        workspace_version: string_at(&value, &["workspace", "package", "version"]),
        wasm: is_wasm(&value),
        ..CargoFacts::default()
    };
    let members = member_dirs(root, &value);
    if let Some(package) = package_of(root, &value, Path::new(".")) {
        facts.wasm |= package.1;
        facts.packages.push(package.0);
    }
    for member in members {
        let member_manifest = member.join(CARGO_MANIFEST);
        let Ok(text) = std::fs::read_to_string(&member_manifest) else {
            continue;
        };
        let member_value = parse_manifest(&text, &member_manifest)?;
        let relative = member.strip_prefix(root).unwrap_or(&member).to_path_buf();
        if let Some((package, wasm)) = package_of(root, &member_value, &relative) {
            facts.wasm |= wasm;
            facts.packages.push(package);
        }
    }
    Ok(Some(facts))
}

/// The workspace member directories of a root manifest.
fn member_dirs(root: &Path, manifest: &toml::Value) -> Vec<PathBuf> {
    let Some(members) = manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(toml::Value::as_array)
    else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    for member in members.iter().filter_map(toml::Value::as_str) {
        if let Some(base) = member.strip_suffix("/*") {
            let Ok(entries) = std::fs::read_dir(root.join(base)) else {
                continue;
            };
            let mut expanded: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.join(CARGO_MANIFEST).is_file())
                .collect();
            expanded.sort();
            dirs.extend(expanded);
        } else {
            let path = root.join(member);
            if path.join(CARGO_MANIFEST).is_file() {
                dirs.push(path);
            }
        }
    }
    dirs
}

/// The package one manifest declares, plus whether it looks like a wasm library.
fn package_of(root: &Path, manifest: &toml::Value, relative: &Path) -> Option<(Package, bool)> {
    let name = string_at(manifest, &["package", "name"])?;
    let publishable = manifest
        .get("package")
        .and_then(|package| package.get("publish"))
        .and_then(toml::Value::as_bool)
        != Some(false);
    let mut binaries: Vec<String> = manifest
        .get("bin")
        .and_then(toml::Value::as_array)
        .map(|bins| {
            bins.iter()
                .filter_map(|bin| string_at(bin, &["name"]))
                .collect()
        })
        .unwrap_or_default();
    let directory = root.join(relative);
    if directory.join("src").join("main.rs").is_file() && binaries.is_empty() {
        binaries.push(name.clone());
    }
    if let Ok(entries) = std::fs::read_dir(directory.join("src").join("bin")) {
        let mut extra: Vec<String> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                (path.extension().is_some_and(|extension| extension == "rs"))
                    .then(|| {
                        path.file_stem()
                            .map(|stem| stem.to_string_lossy().into_owned())
                    })
                    .flatten()
            })
            .collect();
        extra.sort();
        binaries.extend(extra);
    }
    Some((
        Package {
            name,
            version: string_at(manifest, &["package", "version"]),
            publishable,
            binaries,
        },
        is_wasm(manifest),
    ))
}

/// Whether one manifest describes a wasm library.
fn is_wasm(manifest: &toml::Value) -> bool {
    let cdylib = manifest
        .get("lib")
        .and_then(|lib| lib.get("crate-type"))
        .and_then(toml::Value::as_array)
        .is_some_and(|kinds| {
            kinds
                .iter()
                .filter_map(toml::Value::as_str)
                .any(|kind| kind == "cdylib")
        });
    let wasm_bindgen = ["dependencies", "dev-dependencies"]
        .iter()
        .filter_map(|table| manifest.get(*table))
        .any(|table| table.get("wasm-bindgen").is_some());
    cdylib || wasm_bindgen
}

/// Reads `package.json`, when the repository has one.
fn npm_facts(root: &Path) -> Result<Option<NpmFacts>> {
    let path = root.join(NPM_MANIFEST);
    if !path.is_file() {
        return Ok(None);
    }
    let text = read(root, NPM_MANIFEST)?;
    let value = serde_json::from_str::<serde_json::Value>(&text)
        .with_context(|| format!("{} is not valid JSON", path.display()))?;
    let Some(name) = value.get("name").and_then(serde_json::Value::as_str) else {
        bail!("{NPM_MANIFEST} declares no name");
    };
    Ok(Some(NpmFacts {
        name: name.to_owned(),
        version: value
            .get("version")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        private: value
            .get("private")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    }))
}

/// The Rust channel the repository pins, or `stable`.
fn toolchain(root: &Path) -> String {
    let Ok(text) = std::fs::read_to_string(root.join("rust-toolchain.toml")) else {
        return "stable".to_owned();
    };
    let Ok(value) = toml::from_str::<toml::Value>(&text) else {
        return "stable".to_owned();
    };
    string_at(&value, &["toolchain", "channel"]).unwrap_or_else(|| "stable".to_owned())
}

/// A string at a nested key path.
fn string_at(value: &toml::Value, keys: &[&str]) -> Option<String> {
    let mut cursor = value;
    for key in keys {
        cursor = cursor.get(*key)?;
    }
    cursor.as_str().map(str::to_owned)
}
