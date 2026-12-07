//! The `do-harness trace` action enum.
//!
//! Split out of `cli/actions.rs`, which crossed the modularity cap when `find`
//! joined the subcommands; the enum is re-exported from its old path so no
//! caller changes.

use clap::Subcommand;

use crate::report::Format;

/// Available trace actions.
#[derive(Debug, Subcommand)]
pub enum TraceAction {
    /// Record a trace of an executed command and its resolution.
    Add {
        /// Session identifier grouping related traces.
        #[arg(long)]
        session: String,
        /// Owning task id.
        #[arg(long, value_name = "ID")]
        task: Option<i64>,
        /// The command that was executed.
        #[arg(long)]
        command: Option<String>,
        /// Error diff or failure output captured.
        #[arg(long = "error-diff")]
        error_diff: Option<String>,
        /// Steps taken to resolve the failure.
        #[arg(long = "resolution-steps")]
        resolution_steps: Option<String>,
    },
    /// Print traces for a session.
    List {
        /// Session identifier.
        #[arg(long)]
        session: String,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Find recorded traces by a literal fragment of a command, error, or
    /// resolution.
    Find {
        /// Literal text to match; `%` and `_` are matched literally.
        #[arg(long, value_name = "TEXT")]
        query: String,
        /// Maximum number of matches.
        #[arg(long, value_name = "N")]
        limit: Option<u32>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// List distinct trace session identifiers.
    Sessions {
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
}
