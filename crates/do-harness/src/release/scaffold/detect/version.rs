//! Where the version lives, and what it holds (#916).
//!
//! Detection answers one question with several shapes: a Cargo workspace table, a
//! single-crate manifest, a `VERSION` file, a `package.json` field, or a Python
//! `__version__`. The order they are tried in is the documented precedence, and
//! every candidate found is returned so the report can name the ones it did not
//! choose.

use std::path::Path;

use anyhow::{Context, Result};

use super::{Ecosystem, VersionSource};
use crate::config::release::ReleaseTargetKind;

/// Every version-bearing file, in precedence order.
///
/// The order is the documented tie-break: a workspace version beats a
/// single-crate one, a `VERSION` file beats a `package.json`, and a Python
/// `__version__` comes last. Everything after the first stays in the report as
/// an alternative, so a second copy of the version is never silently ignored.
pub(super) fn candidates(root: &Path, ecosystems: &[Ecosystem]) -> Result<Vec<VersionSource>> {
    let mut found = Vec::new();
    if ecosystems.contains(&Ecosystem::Rust) {
        found.extend(cargo_source(root)?);
    }
    if let Some(version) = read_trimmed(&root.join("VERSION")) {
        found.push(VersionSource {
            kind: ReleaseTargetKind::FileVersion,
            path: "VERSION".to_owned(),
            version,
        });
    }
    if ecosystems.contains(&Ecosystem::Node) {
        if let Some(version) = json_version(root)? {
            found.push(VersionSource {
                kind: ReleaseTargetKind::JsonField,
                path: "package.json".to_owned(),
                version,
            });
        }
    }
    if ecosystems.contains(&Ecosystem::Python) {
        found.extend(python_source(root));
    }
    Ok(found)
}

/// The Cargo version: the workspace table first, then a single-crate one.
fn cargo_source(root: &Path) -> Result<Vec<VersionSource>> {
    let manifest = root.join("Cargo.toml");
    let body = std::fs::read_to_string(&manifest)
        .with_context(|| format!("cannot read {}", manifest.display()))?;
    let parsed: toml::Value = toml::from_str(&body)
        .map_err(|error| anyhow::anyhow!("cannot parse {}: {error}", manifest.display()))?;
    let mut found = Vec::new();
    for (kind, value) in [
        (
            ReleaseTargetKind::CargoWorkspace,
            parsed
                .get("workspace")
                .and_then(|workspace| workspace.get("package"))
                .and_then(|package| package.get("version")),
        ),
        (
            ReleaseTargetKind::CargoPackage,
            parsed
                .get("package")
                .and_then(|package| package.get("version")),
        ),
    ] {
        if let Some(version) = value
            .and_then(toml::Value::as_str)
            .filter(|text| !text.is_empty())
        {
            found.push(VersionSource {
                kind,
                path: "Cargo.toml".to_owned(),
                version: version.to_owned(),
            });
        }
    }
    Ok(found)
}

/// The top-level `"version"` of `package.json`.
fn json_version(root: &Path) -> Result<Option<String>> {
    let path = root.join("package.json");
    let body = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    let parsed: serde_json::Value = serde_json::from_str(&body)
        .map_err(|error| anyhow::anyhow!("cannot parse {}: {error}", path.display()))?;
    Ok(parsed
        .get("version")
        .and_then(serde_json::Value::as_str)
        .filter(|version| !version.is_empty())
        .map(str::to_owned))
}

/// The `__version__` of the first Python import package under the usual roots.
fn python_source(root: &Path) -> Option<VersionSource> {
    for relative in python_modules(root) {
        let Ok(body) = std::fs::read_to_string(root.join(&relative)) else {
            continue;
        };
        if let Some(version) = dunder_version(&body) {
            return Some(VersionSource {
                kind: ReleaseTargetKind::PythonDunder,
                path: relative,
                version,
            });
        }
    }
    None
}

/// The `__init__.py` candidates, deterministically ordered.
fn python_modules(root: &Path) -> Vec<String> {
    let mut found = vec!["__init__.py".to_owned()];
    for parent in ["", "src/"] {
        for name in subdirectory_names(&root.join(if parent.is_empty() { "." } else { parent })) {
            let relative = format!("{parent}{name}/__init__.py");
            if root.join(&relative).is_file() {
                found.push(relative);
            }
        }
    }
    found
}

/// The sorted directory names under `directory`.
pub(super) fn subdirectory_names(directory: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The `__version__ = "…"` of a Python body.
fn dunder_version(body: &str) -> Option<String> {
    for line in body.lines() {
        let Some(rest) = line.trim().strip_prefix("__version__") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(quote) = rest
            .chars()
            .next()
            .filter(|quote| *quote == '"' || *quote == '\'')
        else {
            continue;
        };
        let Some((value, _)) = rest[quote.len_utf8()..].split_once(quote) else {
            continue;
        };
        if !value.is_empty() {
            return Some(value.to_owned());
        }
    }
    None
}

/// The whitespace-trimmed body of `path`, when it is a non-empty file.
fn read_trimmed(path: &Path) -> Option<String> {
    let body = std::fs::read_to_string(path).ok()?;
    let trimmed = body.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}
