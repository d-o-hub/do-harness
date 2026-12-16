//! The `docs` subcommand surface: generated-block sync and the link gate.
//!
//! Two capabilities share one command path and distinct error types (one drifts,
//! the other finds a broken link), so the mapping to process exit codes lives
//! here rather than in the main dispatcher, which stays a table of commands.

use std::path::Path;

use crate::CliError;
use crate::cli::DocsAction;

/// Routes one `docs` action to its capability.
pub(crate) fn run(root: &Path, action: &DocsAction) -> Result<(), CliError> {
    match action {
        DocsAction::Sync { .. } => {
            crate::docs_generation::run(root, action).map_err(|err| match err {
                crate::docs_generation::SyncError::Violation(message) => {
                    CliError::Verify(anyhow::anyhow!(message))
                }
                crate::docs_generation::SyncError::Usage(message) => {
                    CliError::Usage(anyhow::anyhow!(message))
                }
            })
        }
        DocsAction::Init => crate::docs_generation::run_init(root).map_err(|err| match err {
            crate::docs_generation::InitError::Violation(message) => {
                CliError::Verify(anyhow::anyhow!(message))
            }
            crate::docs_generation::InitError::Usage(message) => {
                CliError::Usage(anyhow::anyhow!(message))
            }
        }),
        DocsAction::Examples => crate::docs_examples::run(root).map_err(|err| match err {
            crate::docs_examples::ExamplesError::Violation(message) => {
                CliError::Verify(anyhow::anyhow!(message))
            }
            crate::docs_examples::ExamplesError::Usage(message) => {
                CliError::Usage(anyhow::anyhow!(message))
            }
        }),
        DocsAction::Pins { contracts, format } => {
            crate::docs_pins::run(root, contracts.as_deref(), *format).map_err(|err| match err {
                crate::docs_pins::PinsError::Violation(message) => {
                    CliError::Verify(anyhow::anyhow!(message))
                }
                crate::docs_pins::PinsError::Usage(message) => {
                    CliError::Usage(anyhow::anyhow!(message))
                }
            })
        }
        DocsAction::Links { contracts, mode } => {
            crate::docs_links::run(root, contracts.as_deref(), *mode).map_err(|err| match err {
                crate::docs_links::LinksError::Violation(message) => {
                    CliError::Verify(anyhow::anyhow!(message))
                }
                crate::docs_links::LinksError::Usage(message) => {
                    CliError::Usage(anyhow::anyhow!(message))
                }
            })
        }
    }
}
