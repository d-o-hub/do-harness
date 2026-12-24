//! Mechanical CLI documentation generation, and the gate that guards it.
//!
//! The CLI definitions are the single source of truth for the mechanical facts
//! a reference document must repeat: command paths, aliases, usage lines,
//! argument arity, required status, defaults, possible values, and help text.
//! This module reflects over `Cli::command()` and renders:
//!
//! - the delimited command table in `README.md` (`cli-commands`);
//! - the global-options and per-command blocks in `docs/cli.md`
//!   (`cli-globals`, `cli-contract <path>`);
//! - the machine-readable contract at `tests/fixtures/cli-contract.json`
//!   that example tooling consumes instead of scraping formatted help.
//!
//! [`command::run_contract`] is the one gate implementation: it compares the
//! committed blocks against the render (newline-normalized) and reports file,
//! section, expected/actual, and the repair command. `do-harness docs sync`
//! is the shipped surface and `sync::generated_docs_are_in_sync` the
//! maintenance test, both driven by it; writes are refused while `CI` is set
//! and structurally missing or obsolete regions are never inserted or deleted
//! automatically.
//!
//! Clap 4.6.6 exposes no public getters for `requires`/`conflicts`
//! relationships, so those are the one facet this walk cannot record;
//! `cli_tests.rs` pins the two relationships the CLI uses at parse level.

#![allow(clippy::unwrap_used, clippy::expect_used)]

pub mod command;
pub mod contract;
mod init;
mod markers;
mod render;
mod sync;
#[cfg(test)]
mod tests;

pub use command::{SyncError, run};
pub use contract::{ArgContract, CliContract, CommandContract, build};
pub use init::{InitError, run as run_init};
