//! The closed sets a release profile is built from.
//!
//! Every fact a scaffolded workflow is rendered from is a variant of a closed
//! set rather than a free string: the renderer matches on the variant, so a value
//! outside the set cannot reach a template, and a new kind of version source is a
//! compile error at every match instead of a silent fallback.

use serde::Serialize;

/// Where a repository keeps the one version its artifacts are stamped from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum VersionSource {
    /// `[workspace.package] version` of a Cargo workspace root.
    CargoWorkspace {
        /// Manifest path, relative to the repository root.
        path: String,
    },
    /// `[package] version` of a single Cargo package.
    CargoPackage {
        /// Manifest path, relative to the repository root.
        path: String,
    },
    /// A file holding nothing but `MAJOR.MINOR.PATCH`.
    VersionFile {
        /// File path, relative to the repository root.
        path: String,
    },
    /// The `version` field of a `package.json`.
    PackageJson {
        /// File path, relative to the repository root.
        path: String,
    },
}

impl VersionSource {
    /// The name this source carries in the report and in `--format json`.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::CargoWorkspace { .. } => "cargo-workspace",
            Self::CargoPackage { .. } => "cargo-package",
            Self::VersionFile { .. } => "version-file",
            Self::PackageJson { .. } => "package-json",
        }
    }

    /// The file the version is read from.
    pub(crate) fn path(&self) -> &str {
        match self {
            Self::CargoWorkspace { path }
            | Self::CargoPackage { path }
            | Self::VersionFile { path }
            | Self::PackageJson { path } => path,
        }
    }
}

/// What the workflow builds and attaches to a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Artifact {
    /// Prebuilt binaries for the declared target triples.
    Native,
    /// A `wasm32-unknown-unknown` package built with `wasm-pack`.
    Wasm,
}

impl Artifact {
    /// The name this artifact carries in the report and in `--format json`.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Wasm => "wasm",
        }
    }
}

/// Where a release is delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Publish {
    /// A `GitHub` Release carrying the built artifacts.
    GithubRelease,
    /// A crate, through `cargo publish`.
    CratesIo,
    /// An npm package, through `npm publish`.
    Npm,
}

impl Publish {
    /// The name this destination carries in the report and in `--format json`.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::GithubRelease => "github-release",
            Self::CratesIo => "crates-io",
            Self::Npm => "npm",
        }
    }
}

/// The `MAJOR.MINOR.PATCH` core of `text`, when `text` is exactly that.
///
/// A leading `v` is accepted and dropped, because a `VERSION` file is written by
/// hand; a pre-release or build suffix is kept, because a version that carries one
/// still names one version. Anything else — an empty file, a placeholder, a
/// range, a date — is not a version, and the caller must refuse rather than stamp
/// artifacts with it.
pub(crate) fn semver_only(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let trimmed = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    let patch = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let numeric = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (numeric(major) && numeric(minor) && numeric(patch)).then(|| trimmed.to_owned())
}
