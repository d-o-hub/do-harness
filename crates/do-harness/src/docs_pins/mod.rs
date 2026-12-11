//! `do-harness docs pins` — every documented install pin matches the workspace
//! version.
//!
//! Port of `scripts/check-docs-pins.sh` (#684). The README and the adoption guide
//! tell adopters to install a release by tag; nothing regenerated those tags, so
//! the snippets silently pinned `v0.2.1` for five minor releases while the
//! capabilities around them changed. This is the feedback half — the release
//! tooling rewrites the pins, and this command proves they match.
//!
//! The policy is the `[pins]` table of `docs/contracts.toml`, so the documents
//! that carry install instructions are declared once, next to the documents the
//! link and example gates read:
//!
//! ```toml
//! [pins]
//! files = ["README.md", "docs/adoption.md"]
//! ```
//!
//! Two deliberate differences from the script. A missing `[pins]` table, or one
//! that names no readable document, is a usage error instead of a green run:
//! a check that matches nothing cannot fail. And the script's `--self-test` is
//! native unit tests here, so both directions are proven on every `cargo test`
//! rather than only when a sensor passes the flag.
//!
//! Exit codes follow the CLI contract: 0 every pin matches, 1 a stale pin (or a
//! workspace version that cannot be read), 2 usage (an unreadable policy, no
//! declared files, or no readable document).

use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::docs_links::command::DEFAULT_CONTRACTS;
use crate::report::Format;

/// One document's stale install pin.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Finding {
    /// Document path, relative to the workspace root.
    pub path: String,
    /// 1-based line the pin was read from.
    pub line: usize,
    /// The pin the document states, e.g. `v0.2.1`.
    pub pin: String,
}

/// The result of one `docs pins` run.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Report {
    /// The workspace version every pin must equal.
    pub version: String,
    /// Stale pins, in document/line order.
    pub findings: Vec<Finding>,
    /// `findings.len()`, carried so a JSON reader needs no second pass.
    pub findings_count: usize,
}

/// A `docs pins` run that must map to a specific exit code.
#[derive(Debug)]
pub enum PinsError {
    /// A stale pin, or a workspace version that cannot be read: exit 1.
    Violation(String),
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for PinsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(message) | Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for PinsError {}

#[derive(Debug, Deserialize)]
struct Policy {
    #[serde(default)]
    pins: Option<PinPolicy>,
}

#[derive(Debug, Deserialize)]
struct PinPolicy {
    #[serde(default)]
    files: Vec<String>,
}

/// Runs the check and reports it in the reference implementation's wording.
///
/// # Errors
///
/// [`PinsError::Violation`] when a pin is stale, and [`PinsError::Usage`] when
/// the policy or the document set cannot be trusted.
pub fn run(root: &Path, contracts: Option<&Path>, format: Format) -> Result<(), PinsError> {
    let report = check(root, contracts)?;
    match format {
        Format::Json => {
            let body = crate::report::json_pretty(&report)
                .map_err(|error| PinsError::Usage(error.to_string()))?;
            println!("{body}");
        }
        Format::Text => {
            for finding in &report.findings {
                println!(
                    "FAIL: {}:{} pins {} but the workspace is v{}",
                    finding.path, finding.line, finding.pin, report.version
                );
            }
            println!("FINDINGS: {}", report.findings_count);
        }
    }
    if report.findings.is_empty() {
        Ok(())
    } else {
        Err(PinsError::Violation(format!(
            "{} documented install pin(s) do not match the workspace version",
            report.findings_count
        )))
    }
}

/// Checks every declared document, returning the stale pins it states.
///
/// # Errors
///
/// [`PinsError::Violation`] when `Cargo.toml` carries no
/// `[workspace.package].version`, and [`PinsError::Usage`] when the policy
/// declares no readable document.
pub fn check(root: &Path, contracts: Option<&Path>) -> Result<Report, PinsError> {
    let contracts = contracts.map_or_else(|| PathBuf::from(DEFAULT_CONTRACTS), Path::to_path_buf);
    let contracts = if contracts.is_absolute() {
        contracts
    } else {
        root.join(contracts)
    };
    let version = workspace_version(root)?;
    let body = std::fs::read_to_string(&contracts).map_err(|error| {
        PinsError::Usage(format!(
            "cannot read the pin policy at {}: {error}",
            contracts.display()
        ))
    })?;
    let policy: Policy = toml::from_str(&body).map_err(|error| {
        PinsError::Usage(format!(
            "cannot parse the pin policy at {}: {error}",
            contracts.display()
        ))
    })?;
    let files = policy.pins.map(|pins| pins.files).unwrap_or_default();
    if files.is_empty() {
        return Err(PinsError::Usage(format!(
            "{} declares no [pins] files; a pin check over no document cannot fail",
            contracts.display()
        )));
    }
    let mut findings = Vec::new();
    let mut readable = 0usize;
    for relative in &files {
        let path = root.join(relative);
        let Ok(text) = std::fs::read_to_string(&path) else {
            // An adopter need not carry every declared document; a missing one
            // is simply not a claim to check.
            continue;
        };
        readable += 1;
        for (index, line) in text.lines().enumerate() {
            let Some(pin) = install_pin(line) else {
                continue;
            };
            if pin != format!("v{version}") {
                findings.push(Finding {
                    path: relative.clone(),
                    line: index + 1,
                    pin,
                });
            }
        }
    }
    if readable == 0 {
        return Err(PinsError::Usage(format!(
            "none of the {} document(s) declared by {} could be read",
            files.len(),
            contracts.display()
        )));
    }
    let findings_count = findings.len();
    Ok(Report {
        version,
        findings,
        findings_count,
    })
}

/// The `[workspace.package].version` of the workspace root, without a `v`.
fn workspace_version(root: &Path) -> Result<String, PinsError> {
    let manifest = root.join("Cargo.toml");
    let body = std::fs::read_to_string(&manifest).map_err(|error| {
        PinsError::Violation(format!("cannot read {}: {error}", manifest.display()))
    })?;
    let parsed: toml::Value = toml::from_str(&body).map_err(|error| {
        PinsError::Violation(format!("cannot parse {}: {error}", manifest.display()))
    })?;
    parsed
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .filter(|version| !version.trim().is_empty())
        .map(|version| version.trim().to_owned())
        .ok_or_else(|| {
            PinsError::Violation(format!(
                "{} has no [workspace.package].version",
                manifest.display()
            ))
        })
}

/// The version pin a line states, when it is an install instruction.
///
/// Only a line carrying `--version v<digit>` is an install snippet; prose and
/// historical transcripts are not, which is why `docs/releasing.md` is absent
/// from the policy rather than special-cased here.
fn install_pin(line: &str) -> Option<String> {
    let start = line.find("--version v")?;
    let rest = &line[start + "--version ".len()..];
    let mut pin = String::new();
    for (offset, character) in rest.char_indices() {
        let digits_or_dot = character.is_ascii_digit() || character == '.';
        let leading_v = offset == 0 && character == 'v';
        if !digits_or_dot && !leading_v {
            break;
        }
        pin.push(character);
    }
    // `--version v` with nothing after it states no pin at all.
    (pin.chars().any(|character| character.is_ascii_digit())).then_some(pin)
}

#[cfg(test)]
mod tests;
