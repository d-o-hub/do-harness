//! `do-harness docs links` — the maintained-document link gate as a native
//! command.
//!
//! Port of `scripts/docs.py links --check` (#684). That entry point needed a
//! Python 3.11+ interpreter, `markdown-it-py`, and this checkout's `scripts/`
//! directory before it could measure anything, which is exactly what a shipped
//! gate must not require. This command parses `CommonMark` with `pulldown-cmark`,
//! reads the policy with `toml`, and enumerates documents with `git ls-files`.
//!
//! Exit codes follow the CLI contract: 0 every local link and anchor resolves,
//! 1 findings, 2 usage or environment (an unreadable policy, a contradicting
//! rule, an unclassified document, or no inventory at all).

use std::fmt;
use std::path::{Path, PathBuf};

use super::check;
use super::inventory::InventoryError;

/// Where a run may look for documents.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Mode {
    /// The index plus non-ignored untracked files: a maintained document is
    /// checked before it is staged.
    #[default]
    Local,
    /// The index only.
    Ci,
}

/// A `docs links` run that must map to a specific exit code.
#[derive(Debug)]
pub enum LinksError {
    /// At least one link, anchor, or policy finding: exit 1.
    Violation(String),
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for LinksError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(message) | Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for LinksError {}

impl From<InventoryError> for LinksError {
    fn from(error: InventoryError) -> Self {
        Self::Usage(error.0)
    }
}

/// The default policy path, relative to the workspace root.
pub const DEFAULT_CONTRACTS: &str = "docs/contracts.toml";

/// Runs the check and reports it in the reference implementation's wording.
///
/// # Errors
///
/// [`LinksError::Violation`] when a link or anchor does not resolve, and
/// [`LinksError::Usage`] when the policy or discovery cannot be trusted.
pub fn run(root: &Path, contracts: Option<&Path>, mode: Mode) -> Result<(), LinksError> {
    let contracts = contracts.map_or_else(|| PathBuf::from(DEFAULT_CONTRACTS), Path::to_path_buf);
    let contracts = if contracts.is_absolute() {
        contracts
    } else {
        root.join(contracts)
    };
    let report = check::check(root, &contracts, mode == Mode::Local)?;
    for warning in &report.warnings {
        println!("{warning}");
    }
    if report.errors.is_empty() {
        println!(
            "Link check OK: all local links and anchors are valid ({} maintained document(s), {} canonical alias(es)).",
            report.maintained, report.aliases
        );
        return Ok(());
    }
    for error in &report.errors {
        eprintln!("{error}");
    }
    Err(LinksError::Violation(format!(
        "\nLink check FAILED: {} error(s) found.",
        report.errors.len()
    )))
}
