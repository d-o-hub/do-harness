//! The version arithmetic the release derivation is built on.
//!
//! Port of `scripts/release-manager.sh`'s `RE_VERSION`/`require_version`
//! (lines 168–178), `next_version` (396–408) and `version_lt` (410–429). The
//! validator is strict on purpose: this pipeline publishes plain
//! `MAJOR.MINOR.PATCH` only, so pre-release and build metadata are refused
//! before a value can reach a manifest.

use std::fmt;

use anyhow::Result;

/// The bump the derivation proposed for one commit range.
///
/// `None`, `Pending`, `HeldRename` and `PendingRelease` are outcomes rather
/// than arithmetic; [`Bump::as_str`] keeps the script's spelling so the report
/// stays byte-comparable with `scripts/release-manager.sh`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bump {
    /// Breaking change at >= 1.0, otherwise the minor bump.
    Major,
    /// A feature, or a breaking change at 0.x.
    Minor,
    /// `fix`/`perf`, a non-conventional subject, or any range at `0.0.x`.
    Patch,
    /// Nothing releasable landed.
    None,
    /// `main` carries a version with no tag: the missing step is a tag.
    Pending,
    /// A shipped-surface rename awaits human confirmation (issue #606).
    HeldRename,
    /// The basis tag has no published release, so finishing it comes first.
    PendingRelease,
}

impl Bump {
    /// The script's spelling of this outcome (`print_plain`/`print_json`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Patch => "patch",
            Self::None => "none",
            Self::Pending => "pending",
            Self::HeldRename => "held-rename",
            Self::PendingRelease => "pending-release",
        }
    }
}

/// A parsed `MAJOR.MINOR.PATCH` version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// Major component.
    pub major: u64,
    /// Minor component.
    pub minor: u64,
    /// Patch component.
    pub patch: u64,
}

impl Version {
    /// Parses a full-string numeric `MAJOR.MINOR.PATCH`, and nothing else.
    ///
    /// The shell glob this replaces (`[0-9]*.[0-9]*.[0-9]*`) accepted
    /// `1.2.3.4`, `1.2.3-rc1` and `1.2.3; rm -rf /` — `*` is a wildcard, not a
    /// quantifier — and the accepted value was then interpolated into the
    /// `sed` expression that rewrites a manifest. Each component is
    /// `0|[1-9][0-9]*` rather than `[0-9]+`, because a leading zero
    /// (`01.2.3`) is not a semver component and then breaks `$((…))`
    /// arithmetic (bash reads `08` as octal and errors). Source: script lines
    /// 160–167.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let mut parts = raw.split('.');
        let major = parse_component(parts.next()?)?;
        let minor = parse_component(parts.next()?)?;
        let patch = parse_component(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    /// Parses `raw`, failing with the script's diagnostic naming `origin`.
    ///
    /// The trailing clause is verbatim from `require_version` (line 174) so a
    /// log consumer that matched the script's message still matches here.
    ///
    /// # Errors
    ///
    /// Returns an error when `raw` is not a plain `MAJOR.MINOR.PATCH`.
    pub fn require(raw: &str, origin: &str) -> Result<Self> {
        Self::parse(raw).ok_or_else(|| {
            anyhow::anyhow!("'{raw}' is not a MAJOR.MINOR.PATCH version (from {origin})")
        })
    }

    /// The version `bump` advances to; `None`/`Pending`/`held` states keep it.
    ///
    /// Port of `next_version` (script lines 395–408).
    #[must_use]
    pub const fn advance(self, bump: Bump) -> Self {
        match bump {
            Bump::Major => Self {
                major: self.major + 1,
                minor: 0,
                patch: 0,
            },
            Bump::Minor => Self {
                major: self.major,
                minor: self.minor + 1,
                patch: 0,
            },
            Bump::Patch => Self {
                major: self.major,
                minor: self.minor,
                patch: self.patch + 1,
            },
            Bump::None | Bump::Pending | Bump::HeldRename | Bump::PendingRelease => self,
        }
    }

    /// The `(major, minor)` prefix the bump policy reads.
    ///
    /// `decide_bump` (script lines 365–394) branches on the major and the minor
    /// alone: `0.0.x` stays on patches, and the major is the breaking boundary.
    #[must_use]
    pub const fn phase(self) -> (u64, u64) {
        (self.major, self.minor)
    }
}

/// Whether a tag is a `vMAJOR.MINOR.PATCH` release tag.
///
/// Mirrors `latest_tag`'s filter `^v[0-9]+\.[0-9]+\.[0-9]+$` (script line 204)
/// and `release_identity.py`'s `TAG_RE` (`^v(\d+)\.(\d+)\.(\d+)$`), the
/// repository's one spelling of a release tag. Both accept any digit run, so a
/// leading zero is tolerated here: this filter decides which tag is a basis,
/// and rejecting one the script would accept would derive from a different
/// baseline. ([`Version::parse`] stays strict, because a value it accepts
/// reaches a manifest.)
#[must_use]
pub fn is_release_tag(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix('v') else {
        return false;
    };
    let parts: [&str; 3] = {
        let mut parts = rest.split('.');
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(a), Some(b), Some(c), None) => [a, b, c],
            _ => return false,
        }
    };
    parts
        .iter()
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

impl fmt::Display for Version {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// One `0|[1-9][0-9]*` component, and nothing a shell would re-read as octal.
fn parse_component(raw: &str) -> Option<u64> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if raw.len() > 1 && raw.starts_with('0') {
        return None;
    }
    raw.parse().ok()
}

/// Whether `a < b`, component by component, with a missing component as `0`.
///
/// Port of `version_lt` (script lines 410–429). `sort -V` would be shorter but
/// it is a GNU extension that BSD sort (macOS) rejects, so the comparison is
/// numeric on the first three components and deliberately not lexical: `0.9.0`
/// is below `0.10.0`. A non-numeric component reads as `0`, which is what the
/// script's failing `[ … -lt … ]` test amounts to.
#[must_use]
pub fn version_lt(a: &str, b: &str) -> bool {
    let left: Vec<&str> = a.split('.').collect();
    let right: Vec<&str> = b.split('.').collect();
    let component = |parts: &[&str], index: usize| -> u64 {
        parts
            .get(index)
            .and_then(|part| part.parse::<u64>().ok())
            .unwrap_or(0)
    };
    for index in 0..3 {
        let (low, high) = (component(&left, index), component(&right, index));
        if low < high {
            return true;
        }
        if low > high {
            return false;
        }
    }
    false
}

/// The release batch threshold: a proposal waits for this many
/// release-worthy commits unless it is forced.
///
/// Port of `MIN_RELEASE_COMMITS` (script line 113). `release_eligible` (lines
/// 180–188) is the function the workflow calls with a derived bump; the
/// `eligible` verb itself is out of scope for this slice, so the rule is
/// encoded and tested here without a CLI surface.
#[allow(dead_code)] // the `eligible` verb lands in the next slice of #679
pub const MIN_RELEASE_COMMITS: u32 = 3;

/// Whether a derived bump clears the batch threshold.
///
/// Port of `release_eligible` (script lines 180–188): only `major`, `minor`
/// and `patch` are release bumps at all (`none`, `pending`, `held-rename` and
/// `pending-release` are never eligible), and `force` is the explicit manual
/// override of the threshold.
#[allow(dead_code)] // the `eligible` verb lands in the next slice of #679
#[must_use]
pub const fn release_eligible(count: u32, bump: Bump, force: bool) -> bool {
    matches!(bump, Bump::Major | Bump::Minor | Bump::Patch)
        && (force || count >= MIN_RELEASE_COMMITS)
}

#[cfg(test)]
#[path = "version_tests.rs"]
mod tests;
