//! Version metadata and formatting.

use std::fmt;

use serde::Serialize;

use crate::report::Format;

/// Version and build metadata for `do-harness`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VersionInfo {
    /// Package name ("do-harness").
    pub name: &'static str,
    /// Cargo semver version.
    pub version: &'static str,
    /// Git commit short SHA if available at build time.
    pub commit: Option<&'static str>,
    /// Git commit date (YYYY-MM-DD) if available at build time.
    pub commit_date: Option<&'static str>,
    /// Whether the build tree had uncommitted changes.
    pub dirty: bool,
    /// Envelope contract revision that versions the SDK-consumed CLI JSON
    /// envelopes (the `version`/`verify`/`status` documents the SDKs parse).
    /// This is NOT the evidence artifact version. The SDKs compare this
    /// integer to their own `SCHEMA_VERSION` and fail closed on mismatch, so it
    /// is bumped only when a breaking shape change lands in the CLI.
    pub sdk_schema_version: u8,
}

impl VersionInfo {
    /// Constructs [`VersionInfo`] from compile-time environment variables.
    #[must_use]
    pub const fn current() -> Self {
        let commit = match option_env!("DO_HARNESS_GIT_SHA") {
            Some(s) if !s.is_empty() => Some(s),
            _ => None,
        };
        let commit_date = match option_env!("DO_HARNESS_GIT_DATE") {
            Some(d) if !d.is_empty() => Some(d),
            _ => None,
        };
        let dirty = match option_env!("DO_HARNESS_GIT_DIRTY") {
            Some(v) => matches!(v.as_bytes(), b"true" | b"1"),
            None => false,
        };

        Self {
            name: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
            commit,
            commit_date,
            dirty,
            sdk_schema_version: 1,
        }
    }

    /// Formats the version string suffix (excluding the binary name) for clap.
    #[must_use]
    pub fn version_suffix(&self) -> String {
        if let (Some(commit), Some(date)) = (self.commit, self.commit_date) {
            let dirty_suffix = if self.dirty { "-dirty" } else { "" };
            format!("{} ({commit}{dirty_suffix} {date})", self.version)
        } else {
            self.version.to_string()
        }
    }

    /// Release tag form of [`Self::version`], matching the published tags.
    ///
    /// Releases are tagged `vX.Y.Z` while Cargo records `X.Y.Z`, so a pin check
    /// that compares one against the other fails on one character. Both are
    /// published: `version` stays the bare semver Cargo and the SDKs use, `tag`
    /// is the string `gh release list` prints.
    #[must_use]
    pub fn tag(&self) -> String {
        format!("v{}", self.version)
    }

    /// Formats version info for display according to the specified [`Format`].
    #[must_use]
    pub fn format(&self, format: Format) -> String {
        match format {
            Format::Text => self.to_string(),
            Format::Json => serde_json::to_string_pretty(&Document {
                name: self.name,
                version: self.version,
                tag: self.tag(),
                commit: self.commit,
                commit_date: self.commit_date,
                dirty: self.dirty,
                sdk_schema_version: self.sdk_schema_version,
            })
            .unwrap_or_default(),
        }
    }
}

/// The `version --format json` document.
///
/// Field order is the order a reader needs the facts in: identity, then the two
/// spellings of the version, then the build stamp the two describe.
#[derive(Debug, Serialize)]
struct Document {
    /// Package name (`do-harness`).
    name: &'static str,
    /// Bare semver, as Cargo records it.
    version: &'static str,
    /// Release tag form (`v` + [`Document::version`]).
    tag: String,
    /// Git commit short SHA when the build carried one.
    commit: Option<&'static str>,
    /// Git commit date (`YYYY-MM-DD`) when the build carried one.
    commit_date: Option<&'static str>,
    /// Whether the build tree had uncommitted changes.
    dirty: bool,
    /// Envelope contract revision the SDKs negotiate against.
    sdk_schema_version: u8,
}

/// Returns the version suffix string for clap attribute usage.
#[must_use]
pub fn version_str() -> &'static str {
    Box::leak(VersionInfo::current().version_suffix().into_boxed_str())
}

impl fmt::Display for VersionInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.name, self.version)?;
        if let (Some(commit), Some(date)) = (self.commit, self.commit_date) {
            let dirty_suffix = if self.dirty { "-dirty" } else { "" };
            write!(f, " ({commit}{dirty_suffix} {date})")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn test_version_info_display_full() {
        let info = VersionInfo {
            name: "do-harness",
            version: "0.1.0",
            commit: Some("a1b2c3d"),
            commit_date: Some("2026-08-19"),
            dirty: false,
            sdk_schema_version: 1,
        };
        assert_eq!(info.to_string(), "do-harness 0.1.0 (a1b2c3d 2026-08-19)");
        assert_eq!(info.version_suffix(), "0.1.0 (a1b2c3d 2026-08-19)");
    }

    #[test]
    fn test_version_info_display_dirty() {
        let info = VersionInfo {
            name: "do-harness",
            version: "0.1.0",
            commit: Some("a1b2c3d"),
            commit_date: Some("2026-08-19"),
            dirty: true,
            sdk_schema_version: 1,
        };
        assert_eq!(
            info.to_string(),
            "do-harness 0.1.0 (a1b2c3d-dirty 2026-08-19)"
        );
        assert_eq!(info.version_suffix(), "0.1.0 (a1b2c3d-dirty 2026-08-19)");
    }

    #[test]
    fn test_version_info_display_no_git() {
        let info = VersionInfo {
            name: "do-harness",
            version: "0.1.0",
            commit: None,
            commit_date: None,
            dirty: false,
            sdk_schema_version: 1,
        };
        assert_eq!(info.to_string(), "do-harness 0.1.0");
        assert_eq!(info.version_suffix(), "0.1.0");
    }

    #[test]
    fn test_version_info_json() {
        let info = VersionInfo {
            name: "do-harness",
            version: "0.1.0",
            commit: Some("a1b2c3d"),
            commit_date: Some("2026-08-19"),
            dirty: false,
            sdk_schema_version: 1,
        };
        let json = info.format(Format::Json);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["name"], "do-harness");
        assert_eq!(value["version"], "0.1.0");
        assert_eq!(
            value["tag"], "v0.1.0",
            "the release tag spelling is published next to the semver"
        );
        assert_eq!(value["commit"], "a1b2c3d");
        assert_eq!(value["commit_date"], "2026-08-19");
        assert_eq!(value["dirty"], false);
        assert_eq!(value["sdk_schema_version"], 1);
        assert!(value["sdk_schema_version"].is_number());
    }

    #[test]
    fn test_version_tag_normalizes_the_v_prefix() {
        let info = VersionInfo {
            name: "do-harness",
            version: "0.11.0",
            commit: None,
            commit_date: None,
            dirty: false,
            sdk_schema_version: 1,
        };
        assert_eq!(info.tag(), "v0.11.0");
        assert_eq!(
            info.tag().strip_prefix('v'),
            Some(info.version),
            "the tag and the semver must differ by the prefix alone"
        );
        let json = info.format(Format::Json);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["tag"], "v0.11.0");
        assert_eq!(value["version"], "0.11.0");
        assert!(
            !value["version"].as_str().unwrap().starts_with('v'),
            "the semver field never carries the release prefix"
        );
    }

    #[test]
    fn test_version_info_json_no_git() {
        let info = VersionInfo {
            name: "do-harness",
            version: "0.1.0",
            commit: None,
            commit_date: None,
            dirty: false,
            sdk_schema_version: 1,
        };
        let json = info.format(Format::Json);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["name"], "do-harness");
        assert_eq!(value["version"], "0.1.0");
        assert!(value["commit"].is_null());
        assert!(value["commit_date"].is_null());
        assert_eq!(value["dirty"], false);
        assert_eq!(value["sdk_schema_version"], 1);
        assert!(value["sdk_schema_version"].is_number());
    }
}
