//! `docs` subcommand action definitions.

use clap::Subcommand;

/// Available `docs` actions.
#[derive(Debug, Clone, Subcommand)]
pub enum DocsAction {
    /// Compare the generated documentation blocks with the CLI definitions;
    /// `--write` rewrites the fixable ones in place.
    Sync {
        /// Compare and report; the default, and the sensor's mode.
        #[arg(long, conflicts_with = "write")]
        check: bool,
        /// Rewrite the out-of-date blocks in place, then re-verify. Refused
        /// while `CI` is set; never inserts or deletes a marker pair.
        #[arg(long)]
        write: bool,
    },
    /// Create the documentation contract an adopting repository does not have:
    /// `docs/cli.md` with a marker pair per generated block, the README
    /// `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`,
    /// and a starter `docs/contracts.toml`. Existing files are never rewritten.
    Init,
    /// Check that every maintained document's local links and anchors resolve.
    Links {
        /// Policy file (default: `docs/contracts.toml`).
        #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
        contracts: Option<std::path::PathBuf>,
        /// Discovery mode: `local` also reads non-ignored untracked files, `ci`
        /// reads the index only.
        #[arg(long, value_enum, default_value_t = crate::docs_links::Mode::Local)]
        mode: crate::docs_links::Mode,
    },
    /// Verify every documented example against its fixture contract.
    Examples,
    /// Check that every documented install pin matches the workspace version.
    Pins {
        /// Policy file (default: `docs/contracts.toml`).
        #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
        contracts: Option<std::path::PathBuf>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = crate::report::Format::Text)]
        format: crate::report::Format,
    },
}
