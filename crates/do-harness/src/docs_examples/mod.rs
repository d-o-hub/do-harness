//! Documented-example verification, natively.
//!
//! Every `<!-- example: … -->` marker in a maintained document classifies the
//! fence below it: `executable` runs against a fixture in
//! `tests/fixtures/docs-examples/manifest.toml`, `parser-check-only` must parse
//! as TOML or JSON, and `illustrative`/`historical` must state why they are not
//! executed. A CLI or config fence with no marker is a finding, because an
//! unclassified command is documentation nobody checks.
//!
//! Ported from `scripts/doc_tools/examples.py` (#684) on top of the inventory
//! `docs links` already uses. [`command::run`] is the shipped surface and the
//! `docs-examples` sensor its gate.

pub mod blocks;
pub mod command;
pub mod manifest;
pub mod marker;
pub mod run;
#[cfg(test)]
mod tests;

pub use command::{ExamplesError, run};
