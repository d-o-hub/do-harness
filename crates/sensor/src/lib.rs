//! Schema contract for installed sensor manifests.
//!
//! An installed sensor command is registered by a root `sensor-plugin.toml`
//! file at a workspace root. The file declares `schema-version = 1` and one
//! `[[plugins]]` record per command, each with a unique `name` and an `argv`
//! array beginning with its program:
//!
//! ```toml
//! schema-version = 1
//!
//! [[plugins]]
//! name = "python.ruff"
//! argv = ["ruff", "check", "."]
//! ```
//!
//! This crate is the single owner of that schema: parsing, version checks,
//! and per-record validation live here, so the CLI and any other consumer
//! agree on what a valid manifest is.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use serde::Deserialize;

/// File name of an installed sensor manifest at a workspace root.
pub const MANIFEST_NAME: &str = "sensor-plugin.toml";

/// Version of the manifest schema this crate understands.
pub const SCHEMA_VERSION: u32 = 1;

/// A parsed sensor manifest.
///
/// Obtain one with [`Manifest::parse`], then consume it with
/// [`Manifest::into_entries`].
#[derive(Debug)]
pub struct Manifest {
    entries: BTreeMap<String, Vec<String>>,
}

impl Manifest {
    /// Parses a manifest document.
    ///
    /// The document must declare `schema-version = 1`; recorded names must be
    /// non-empty ASCII identifiers (`[A-Za-z0-9._-]`), unique, and each must
    /// declare a non-empty program in `argv`.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError::InvalidToml`] when the text is not valid TOML
    /// or contains unknown fields, and the version/name/argv-specific
    /// variants for the corresponding contract violations.
    pub fn parse(input: &str) -> Result<Self, ManifestError> {
        let raw: RawManifest =
            toml::from_str(input).map_err(|source| ManifestError::InvalidToml { source })?;
        if raw.schema_version != SCHEMA_VERSION {
            return Err(ManifestError::UnsupportedSchemaVersion {
                version: raw.schema_version,
            });
        }
        let mut entries = BTreeMap::new();
        for plugin in raw.plugins {
            if plugin.name.is_empty()
                || !plugin
                    .name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
            {
                return Err(ManifestError::InvalidName { name: plugin.name });
            }
            if plugin
                .argv
                .first()
                .is_none_or(|program| program.trim().is_empty())
            {
                return Err(ManifestError::MissingProgram { name: plugin.name });
            }
            if entries.insert(plugin.name.clone(), plugin.argv).is_some() {
                return Err(ManifestError::DuplicateName { name: plugin.name });
            }
        }
        Ok(Self { entries })
    }

    /// Consumes the manifest, returning sensor name to argv pairs in sorted
    /// order.
    #[must_use]
    pub fn into_entries(self) -> BTreeMap<String, Vec<String>> {
        self.entries
    }
}

/// The raw serde shape of a manifest, before validation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawManifest {
    schema_version: u32,
    plugins: Vec<RawPlugin>,
}

/// One `[[plugins]]` record.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlugin {
    name: String,
    argv: Vec<String>,
}

/// Parsing failures for an installed sensor manifest.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    /// The document is not valid TOML or violates the schema shape (unknown
    /// fields, wrong types, missing keys).
    #[error("invalid sensor plugin manifest")]
    InvalidToml {
        /// The underlying TOML parse error.
        #[source]
        source: toml::de::Error,
    },
    /// `schema-version` is not [`SCHEMA_VERSION`].
    #[error("unsupported sensor plugin schema version {version}")]
    UnsupportedSchemaVersion {
        /// The declared schema version.
        version: u32,
    },
    /// A sensor name is empty or uses characters outside
    /// `[A-Za-z0-9._-]`.
    #[error("invalid sensor plugin name '{name}'")]
    InvalidName {
        /// The declared name.
        name: String,
    },
    /// A sensor declares no program in its `argv`.
    #[error("sensor plugin '{name}' must declare a program in argv")]
    MissingProgram {
        /// The sensor name.
        name: String,
    },
    /// Two sensors share a name.
    #[error("duplicate sensor plugin '{name}'")]
    DuplicateName {
        /// The repeated name.
        name: String,
    },
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    const VALID: &str = r#"
schema-version = 1

[[plugins]]
name = "a.lint"
argv = ["tool", "--check", "."]

[[plugins]]
name = "b.lint"
argv = ["other"]
"#;

    #[test]
    fn parses_a_valid_manifest_in_name_order() {
        let entries = Manifest::parse(VALID).unwrap().into_entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries["a.lint"].as_slice(), ["tool", "--check", "."]);
        assert_eq!(entries["b.lint"].as_slice(), ["other"]);
    }

    #[test]
    fn rejects_unknown_fields() {
        let error = Manifest::parse(
            "schema-version = 1\n[[plugins]]\nname = 'a'\nargv = ['x']\nextra = 1\n",
        )
        .unwrap_err();
        assert!(
            matches!(error, ManifestError::InvalidToml { .. }),
            "{error}"
        );
    }

    #[test]
    fn rejects_any_schema_version_other_than_one() {
        for version in ["0", "2", "3", "4294967295"] {
            let text =
                format!("schema-version = {version}\n[[plugins]]\nname = 'a'\nargv = ['x']\n");
            let error = Manifest::parse(&text).unwrap_err();
            assert!(
                matches!(error, ManifestError::UnsupportedSchemaVersion { .. }),
                "{error}"
            );
        }
    }

    #[test]
    fn rejects_an_absent_schema_version_as_a_parse_error() {
        let error = Manifest::parse("[[plugins]]\nname = 'a'\nargv = ['x']\n").unwrap_err();
        assert!(
            matches!(error, ManifestError::InvalidToml { .. }),
            "{error}"
        );
    }

    #[test]
    fn rejects_empty_and_malformed_names() {
        for name in ["", "a b", "a:b"] {
            let text = format!("schema-version = 1\n[[plugins]]\nname = '{name}'\nargv = ['x']\n");
            let error = Manifest::parse(&text).unwrap_err();
            assert!(
                matches!(error, ManifestError::InvalidName { .. }),
                "{error}"
            );
        }
    }

    #[test]
    fn rejects_duplicate_names() {
        let error = Manifest::parse(
            "schema-version = 1\n[[plugins]]\nname = 'a'\nargv = ['x']\n[[plugins]]\nname = 'a'\nargv = ['y']\n",
        )
        .unwrap_err();
        assert!(
            matches!(error, ManifestError::DuplicateName { .. }),
            "{error}"
        );
    }

    #[test]
    fn rejects_empty_argv_and_blank_programs() {
        let empty = Manifest::parse("schema-version = 1\n[[plugins]]\nname = 'a'\nargv = []\n")
            .unwrap_err();
        assert!(
            matches!(empty, ManifestError::MissingProgram { .. }),
            "{empty}"
        );
        let blank = Manifest::parse("schema-version = 1\n[[plugins]]\nname = 'a'\nargv = ['  ']\n")
            .unwrap_err();
        assert!(
            matches!(blank, ManifestError::MissingProgram { .. }),
            "{blank}"
        );
    }

    #[test]
    fn manifest_name_and_schema_version_constants_are_stable() {
        assert_eq!(MANIFEST_NAME, "sensor-plugin.toml");
        assert_eq!(SCHEMA_VERSION, 1);
    }
}
