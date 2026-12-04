//! `docs` subcommand action definitions.

use clap::Subcommand;

/// Available `docs` actions.
///
/// `Copy` because every variant is a pair of flags: the dispatcher hands the
/// parsed action to `docs_generation::run` by value, and a borrow there would
/// outlive its use for no gain.
#[derive(Debug, Clone, Copy, Subcommand)]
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
}
