//! `doctor` check: the workspace's tracked pin versus the newest release.
//!
//! A repository whose compatibility probe tracks a release
//! (`scripts/do-harness-version.txt`) can sit a whole release behind while
//! every hook, sensor and database check stays green, because nothing compared
//! the recorded pin with what has been published. This check asks the upstream
//! tag list — through `git ls-remote`, so it needs no HTTP client and works on
//! every host the CLI supports — and reports the comparison.
//!
//! It is advisory by design: an offline or rate-limited host reports that it
//! could not ask, a workspace with no pin reports the pin as absent, and
//! neither is a failure.

use std::path::Path;
use std::time::Duration;

/// The tracked pin a repository's compatibility probe reads.
pub const PIN_FILE: &str = "scripts/do-harness-version.txt";

/// How long the upstream tag listing may take before the check gives up.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);

/// What the tracked-pin check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinVerdict {
    /// The pin names the newest release.
    Newest {
        /// The version the workspace tracks.
        pin: String,
    },
    /// The pin is older than the newest release.
    Behind {
        /// The version the workspace tracks.
        pin: String,
        /// The newest published release.
        newest: String,
    },
    /// The pin file exists but carries no version.
    NoVersion {
        /// What was read instead.
        detail: String,
    },
    /// The workspace tracks no pin at all.
    Absent,
    /// The pin is recorded but the upstream tag list could not be read.
    Unchecked {
        /// The version the workspace tracks.
        pin: String,
        /// Why the comparison did not run.
        reason: String,
    },
}

impl PinVerdict {
    /// The report line, in `doctor`'s `[OK]`/`[WARN]`/`[SKIP]` vocabulary.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Newest { pin } => format!("  [OK] tracked pin {pin} is the newest release"),
            Self::Behind { pin, newest } => format!(
                "  [WARN] tracked pin {pin} is behind the newest release {newest} (raise pin and validated_through after a measured compat run)"
            ),
            Self::NoVersion { detail } => format!("  [SKIP] tracked pin: {detail}"),
            Self::Absent => format!("  [OK] tracked pin: absent (no {PIN_FILE})"),
            Self::Unchecked { pin, reason } => {
                format!("  [SKIP] tracked pin {pin}: newest release not compared ({reason})")
            }
        }
    }

    /// The same finding as machine-readable JSON.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Self::Newest { pin } => serde_json::json!({"state": "newest", "pin": pin}),
            Self::Behind { pin, newest } => {
                serde_json::json!({"state": "behind", "pin": pin, "newest": newest})
            }
            Self::NoVersion { detail } => {
                serde_json::json!({"state": "no-version", "detail": detail})
            }
            Self::Absent => serde_json::json!({"state": "absent"}),
            Self::Unchecked { pin, reason } => {
                serde_json::json!({"state": "unchecked", "pin": pin, "reason": reason})
            }
        }
    }
}

/// How reading the pin file ended.
enum PinRead {
    /// The pin file records this version.
    Version(String),
    /// There is no pin file.
    Absent,
    /// The pin file exists but could not be usefully read.
    NoVersion(String),
}

/// Compares the workspace's tracked pin with the newest release of `upstream`.
pub async fn check(root: &Path, upstream: &str) -> PinVerdict {
    let pin = match read_pin(root) {
        PinRead::Version(pin) => pin,
        PinRead::Absent => return PinVerdict::Absent,
        PinRead::NoVersion(detail) => return PinVerdict::NoVersion { detail },
    };
    match newest_release(upstream).await {
        Ok(newest) if triple(&newest) > triple(&pin) => PinVerdict::Behind { pin, newest },
        Ok(_) => PinVerdict::Newest { pin },
        Err(reason) => PinVerdict::Unchecked { pin, reason },
    }
}

/// The upstream repository whose releases are compared.
///
/// `DO_HARNESS_UPSTREAM_REPO` overrides it — a fork, or a mirror a CI host can
/// reach — and otherwise the crate's own repository is the tool's identity.
#[must_use]
pub fn upstream_repo() -> String {
    std::env::var("DO_HARNESS_UPSTREAM_REPO")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_REPOSITORY").to_owned())
}

/// Reads the version the tracked pin file records.
fn read_pin(root: &Path) -> PinRead {
    let path = root.join(PIN_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return PinRead::Absent,
        Err(err) => return PinRead::NoVersion(format!("{} unreadable ({err})", path.display())),
    };
    pin_version(&text).map_or_else(
        || PinRead::NoVersion(format!("{} records no version", path.display())),
        PinRead::Version,
    )
}

/// The version a pin file records: a `pin` key when present, else the first
/// version-shaped token in the file.
pub(super) fn pin_version(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        let Some(value) = line
            .strip_prefix("pin")
            .and_then(|rest| rest.trim_start().strip_prefix(['=', ':']))
        else {
            continue;
        };
        if let Some(version) = version_token(value) {
            return Some(version);
        }
    }
    text.split_whitespace().find_map(version_token)
}

/// The `MAJOR.MINOR.PATCH` core of a version-shaped token, without a `v`, a
/// pre-release suffix, or surrounding punctuation.
pub(super) fn version_token(token: &str) -> Option<String> {
    let trimmed = token.trim_matches(|ch: char| {
        matches!(ch, '"' | '\'' | ',' | ';' | '`' | '(' | ')' | '[' | ']')
    });
    let trimmed = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let numbers = triple(core)?;
    Some(format!("{}.{}.{}", numbers.0, numbers.1, numbers.2))
}

/// Up to three dot-separated numbers, for ordering comparisons.
fn triple(version: &str) -> Option<(u64, u64, u64)> {
    let mut numbers = [0u64; 3];
    let mut parts = version.split('.');
    for slot in &mut numbers {
        *slot = parts.next()?.parse().ok()?;
    }
    Some((numbers[0], numbers[1], numbers[2]))
}

/// The newest release tag published by `upstream`.
async fn newest_release(upstream: &str) -> Result<String, String> {
    let mut command = tokio::process::Command::new("git");
    command
        .arg("ls-remote")
        .arg("--tags")
        .arg("--refs")
        .arg(upstream)
        .kill_on_drop(true);
    let output = tokio::time::timeout(LOOKUP_TIMEOUT, command.output())
        .await
        .map_err(|_| {
            format!(
                "the upstream tag list did not answer within {}s",
                LOOKUP_TIMEOUT.as_secs()
            )
        })?
        .map_err(|err| format!("git ls-remote could not run: {err}"))?;
    if !output.status.success() {
        return Err(format!("git ls-remote exited with {}", output.status));
    }
    let listing = String::from_utf8_lossy(&output.stdout);
    tags(&listing)
        .into_iter()
        .max_by_key(|tag| triple(tag))
        .ok_or_else(|| String::from("the upstream published no version tag"))
}

/// The release versions in a `git ls-remote --tags` listing.
pub(super) fn tags(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter_map(|line| line.rsplit('\t').next())
        .filter_map(|reference| reference.strip_prefix("refs/tags/"))
        .filter_map(version_token)
        .collect()
}

#[cfg(test)]
#[path = "pin_tests.rs"]
mod tests;
