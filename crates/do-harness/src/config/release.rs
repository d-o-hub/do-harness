//! The optional `[release]` table: the files a release applies its version to.
//!
//! `release prepare` needs to know which manifests a repository manages, and
//! that set is a property of the adopter, not of the harness. This table is the
//! declaration; the kinds are a closed set so every rewrite has a parser and a
//! test instead of being an arbitrary expression in a config file.
//!
//! The table is optional and defaulted: a config without it parses exactly as
//! before, and `release prepare` then refuses with "no [release] targets
//! configured" rather than guessing a file list.

use serde::{Deserialize, Serialize};

/// Managed-file declarations plus the two steps that shell out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseConfig {
    /// The files a version is written into.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<ReleaseTarget>,
    /// The step that refreshes a lockfile, when the repository has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lockfile: Option<ReleaseCommand>,
    /// The step that regenerates an artifact announcing the version.
    #[serde(default, rename = "man-page", skip_serializing_if = "Option::is_none")]
    pub man_page: Option<ReleaseCommand>,
}

/// One managed file (or family of files) and how its version is written.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseTarget {
    /// One repository-relative path or glob, or a list of them.
    pub path: PathList,
    /// How the version appears in the matched files.
    pub kind: ReleaseTargetKind,
    /// Dependency/pin keys to rewrite, as globs over the key name.
    ///
    /// Required by [`ReleaseTargetKind::CargoDependencyPin`], optional for
    /// [`ReleaseTargetKind::JsonField`], refused elsewhere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    /// The literal prefix a [`ReleaseTargetKind::TextPin`] rewrite anchors
    /// on, `v` excluded (for example `--version v`).
    #[serde(default, rename = "match", skip_serializing_if = "Option::is_none")]
    pub match_prefix: Option<String>,
}

/// How a version is written into a matched file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReleaseTargetKind {
    /// `version = "…"` inside the `[workspace.package]` table.
    #[serde(rename = "cargo-workspace-version")]
    CargoWorkspace,
    /// `version = "…"` inside the `[package]` table, for a single-crate
    /// manifest that declares no `[workspace.package]`.
    #[serde(rename = "cargo-package-version")]
    CargoPackage,
    /// The whole file is the version, for a `VERSION` file adopted as the
    /// single source of truth.
    #[serde(rename = "file-version")]
    FileVersion,
    /// `key = { …, version = "…" }` entries whose key matches `keys`.
    #[serde(rename = "cargo-dependency-version")]
    CargoDependencyPin,
    /// A top-level `"version": "…"`, plus any `"<key>": "…"` matching `keys`.
    #[serde(rename = "json-version")]
    JsonField,
    /// `__version__ = "…"`.
    #[serde(rename = "python-dunder-version")]
    PythonDunder,
    /// Every `<match>vX.Y.Z` occurrence on a line, for install snippets.
    #[serde(rename = "text-version")]
    TextPin,
}

impl ReleaseTargetKind {
    /// The spelling used in `do-harness.toml`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CargoWorkspace => "cargo-workspace-version",
            Self::CargoPackage => "cargo-package-version",
            Self::FileVersion => "file-version",
            Self::CargoDependencyPin => "cargo-dependency-version",
            Self::JsonField => "json-version",
            Self::PythonDunder => "python-dunder-version",
            Self::TextPin => "text-version",
        }
    }

    /// True when this kind carries the release version itself, so the value it
    /// holds is the *current* version rather than a pin of it.
    #[must_use]
    pub fn declares_the_version(self) -> bool {
        matches!(
            self,
            Self::CargoWorkspace
                | Self::CargoPackage
                | Self::FileVersion
                | Self::JsonField
                | Self::PythonDunder
        )
    }
}

/// A command a release runs after the rewrites, such as a lockfile refresh.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseCommand {
    /// The argv, program first. Never a shell string: a config file must not be
    /// able to describe a pipeline.
    pub command: Vec<String>,
}

/// One path or several, so a two-document target stays readable.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum PathList {
    /// A single path or glob.
    One(String),
    /// Several paths or globs.
    Many(Vec<String>),
}

impl PathList {
    /// Iterates the declared paths in order.
    pub fn iter(&self) -> impl Iterator<Item = &String> {
        let (one, many) = match self {
            Self::One(path) => (Some(path), None),
            Self::Many(paths) => (None, Some(paths)),
        };
        one.into_iter().chain(many.into_iter().flatten())
    }

    /// True when nothing is declared.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::One(path) => path.is_empty(),
            Self::Many(paths) => paths.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PathList, ReleaseConfig, ReleaseTargetKind};

    /// Parses a `[release]` table, or panics with the parse error.
    fn parse(body: &str) -> ReleaseConfig {
        match toml::from_str(body) {
            Ok(parsed) => parsed,
            Err(error) => panic!("'{body}' must parse: {error}"),
        }
    }

    #[test]
    fn one_path_and_a_list_deserialize_to_the_same_shape() {
        let empty = parse("");
        assert_eq!(empty.targets.len(), 0);

        let parsed = parse(
            r#"
[[targets]]
path = "Cargo.toml"
kind = "cargo-workspace-version"

[[targets]]
path = ["README.md", "docs/adoption.md"]
kind = "text-version"
match = "--version v"
"#,
        );
        assert_eq!(parsed.targets.len(), 2);
        assert_eq!(parsed.targets[0].kind, ReleaseTargetKind::CargoWorkspace);
        assert_eq!(parsed.targets[1].path.iter().count(), 2);
        assert_eq!(
            parsed.targets[1].match_prefix.as_deref(),
            Some("--version v")
        );
    }

    #[test]
    fn an_unknown_kind_or_key_is_refused() {
        assert!(
            toml::from_str::<ReleaseConfig>(
                "[[targets]]\npath = \"Cargo.toml\"\nkind = \"cargo-version\"\n"
            )
            .is_err(),
            "a misspelled kind must not silently do nothing"
        );
        assert!(
            toml::from_str::<ReleaseConfig>(
                "[[targets]]\npath = \"Cargo.toml\"\nkind = \"cargo-workspace-version\"\npattern = \"x\"\n"
            )
            .is_err(),
            "an unknown key must be refused"
        );
        assert!(
            toml::from_str::<ReleaseConfig>(
                "[[targets]]\npath = \"Cargo.toml\"\nkind = \"cargo-workspace\"\n"
            )
            .is_err(),
            "the wire spelling is the contract, so a variant name is not accepted"
        );
    }

    #[test]
    fn path_lists_report_their_own_emptiness() {
        assert!(PathList::One(String::new()).is_empty());
        assert!(PathList::Many(Vec::new()).is_empty());
        assert!(!PathList::One("Cargo.toml".to_owned()).is_empty());
    }

    #[test]
    fn only_the_version_bearing_kinds_declare_the_version() {
        assert!(ReleaseTargetKind::CargoWorkspace.declares_the_version());
        assert!(ReleaseTargetKind::JsonField.declares_the_version());
        assert!(ReleaseTargetKind::PythonDunder.declares_the_version());
        assert!(!ReleaseTargetKind::CargoDependencyPin.declares_the_version());
        assert!(!ReleaseTargetKind::TextPin.declares_the_version());
        assert_eq!(
            ReleaseTargetKind::JsonField.as_str(),
            "json-version",
            "the spelling is the contract"
        );
    }
}
