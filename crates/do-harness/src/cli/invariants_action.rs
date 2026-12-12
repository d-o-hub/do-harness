//! `invariants` subcommand action definitions.

use clap::Subcommand;

/// Available `invariants` actions.
#[derive(Debug, Clone, Subcommand)]
pub enum InvariantsAction {
    /// Verify every decision header in `plans/invariants.json` — its required
    /// fields, its referenced scripts, and its invariant text.
    Check {
        /// Output format.
        #[arg(long, value_enum, default_value_t = crate::report::Format::Text)]
        format: crate::report::Format,
    },
}
