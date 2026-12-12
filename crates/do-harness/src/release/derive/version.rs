//! Version grammar, arithmetic, and comparison for the release derivation.
//!
//! Every version that reaches a manifest passes through [`require_version`]
//! first: `MAJOR.MINOR.PATCH` and nothing else. Pre-release and build metadata
//! are out of scope on purpose, and a leading zero per component is refused
//! because `01.2.3` is not a semver component and then breaks the increment
//! arithmetic the derived version depends on.

use anyhow::{Result, ensure};

/// Prefix of every release tag (`v1.2.3`).
pub(super) const TAG_PREFIX: char = 'v';

/// The bump class a derivation proposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bump {
    /// Breaking change at or above `1.0`.
    Major,
    /// Feature, or a breaking change below `1.0`.
    Minor,
    /// Fix, perf, non-conventional subject, or the `0.0.x` pre-API phase.
    Patch,
    /// Nothing release-worthy landed.
    None,
    /// The workspace version carries no tag yet: the missing step is a tag.
    Pending,
    /// The basis tag has no published release: finish that release first.
    PendingRelease,
    /// An unconfirmed rename of shipped surface holds the release.
    HeldRename,
}

impl Bump {
    /// The `key=value` and JSON spelling of this class.
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Patch => "patch",
            Self::None => "none",
            Self::Pending => "pending",
            Self::PendingRelease => "pending-release",
            Self::HeldRename => "held-rename",
        }
    }

    /// True for the classes that propose a new version.
    pub(super) fn proposes_a_version(self) -> bool {
        matches!(
            self,
            Self::Major | Self::Minor | Self::Patch | Self::Pending
        )
    }
}

/// `^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`, as a parse.
pub(super) fn is_version(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| canonical(part))
}

/// One `MAJOR`/`MINOR`/`PATCH` component: digits, no leading zero.
fn canonical(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().all(|byte| byte.is_ascii_digit())
        && (part == "0" || !part.starts_with('0'))
}

/// `^v[0-9]+\.[0-9]+\.[0-9]+$` — the tag filter, deliberately looser.
///
/// A tag is a human-supplied baseline selector, not a value that is written
/// into a manifest, so `v01.2.3` selects a baseline here and then fails the
/// version guard if it is also the workspace version.
pub(super) fn is_tag(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix(TAG_PREFIX) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Refuses a value that is not `MAJOR.MINOR.PATCH`, naming where it came from.
pub(super) fn require_version(value: &str, origin: &str) -> Result<()> {
    ensure!(
        is_version(value),
        "'{value}' is not a MAJOR.MINOR.PATCH version (from {origin})"
    );
    Ok(())
}

/// The numeric components of a validated version.
pub(super) fn parts(value: &str) -> (u64, u64, u64) {
    let mut parts = value
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// Component-wise numeric comparison; a missing component reads as `0`.
///
/// `sort -V` would be shorter but it is a GNU extension that BSD sort rejects,
/// and a comparison that cannot run is indistinguishable from "not older".
pub(super) fn less(left: &str, right: &str) -> bool {
    parts(left) < parts(right)
}

/// The version one bump above `current`; `current` itself for a hold.
pub(super) fn next_version(current: &str, bump: Bump) -> String {
    let (major, minor, patch) = parts(current);
    match bump {
        Bump::Major => format!("{}.0.0", major + 1),
        Bump::Minor => format!("{major}.{}.0", minor + 1),
        Bump::Patch => format!("{major}.{minor}.{}", patch + 1),
        Bump::None | Bump::Pending | Bump::PendingRelease | Bump::HeldRename => current.to_owned(),
    }
}

/// True when the comma-separated list contains `want`.
///
/// Spaces are dropped first so a caller that wrote `a, b` is not silently told
/// its tag is unpublished; the comparison itself is exact, because a release
/// tag is.
pub(super) fn list_has(list: &str, want: &str) -> bool {
    list.replace(' ', "").split(',').any(|item| item == want)
}

#[cfg(test)]
mod tests {
    use super::{Bump, is_tag, is_version, less, list_has, next_version, require_version};

    #[test]
    fn versions_are_three_canonical_components() {
        assert!(is_version("0.11.0"));
        assert!(is_version("10.0.99"));
        for bad in [
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.02.3",
            "2.1.0-beta",
            "2.1.0+build",
            "",
            "a.b.c",
        ] {
            assert!(!is_version(bad), "{bad} must not pass the version guard");
            assert!(require_version(bad, "test").is_err());
        }
    }

    #[test]
    fn tags_are_filtered_by_the_looser_grammar() {
        assert!(is_tag("v0.11.0"));
        assert!(is_tag("v01.2.3"));
        assert!(!is_tag("0.11.0"));
        assert!(!is_tag("v0.11"));
        assert!(!is_tag("release-0.11.0"));
    }

    #[test]
    fn comparison_is_numeric_not_lexical() {
        assert!(less("0.9.0", "0.10.0"));
        assert!(less("0.9.9", "1.0.0"));
        assert!(!less("1.0.0", "1.0.0"));
        assert!(!less("2.0.0", "1.9.9"));
    }

    #[test]
    fn receives_one_bump_per_class() {
        assert_eq!(next_version("1.2.3", Bump::Major), "2.0.0");
        assert_eq!(next_version("1.2.3", Bump::Minor), "1.3.0");
        assert_eq!(next_version("1.2.3", Bump::Patch), "1.2.4");
        assert_eq!(next_version("1.2.3", Bump::None), "1.2.3");
        assert_eq!(next_version("1.2.3", Bump::HeldRename), "1.2.3");
    }

    #[test]
    fn published_list_tolerates_spaces_but_not_prefixes() {
        assert!(list_has("v1.0.0,v1.1.0", "v1.1.0"));
        assert!(list_has("v1.0.0, v1.1.0", "v1.0.0"));
        assert!(!list_has("v1.0.0,v1.1.0", "v1.1"));
        assert!(!list_has("", "v1.0.0"));
    }

    #[test]
    fn bump_classes_name_the_script_spellings() {
        assert_eq!(Bump::PendingRelease.as_str(), "pending-release");
        assert_eq!(Bump::HeldRename.as_str(), "held-rename");
        assert!(Bump::Pending.proposes_a_version());
        assert!(!Bump::HeldRename.proposes_a_version());
        assert!(!Bump::None.proposes_a_version());
    }
}
