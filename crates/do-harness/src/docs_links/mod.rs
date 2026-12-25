//! Maintained-document link and anchor checking, natively.
//!
//! `docs/contracts.toml` classifies every Markdown file it discovers; the
//! `maintained` ones are held to link correctness, and a `canonical_alias`
//! carries a distribution-context notice when its canonical target links
//! outside the alias's own directory. [`command::run`] is the shipped surface
//! (`do-harness docs links`), the `docs-links` sensor is its gate, and
//! [`check::check`] is the one implementation both use.
//!
//! [`target`] holds the destination resolution — external prefixes, path and
//! fragment splitting, `.`/`..` normalization, root-escape detection — that the
//! `skills docs` entry-point rule reuses, so a skill link and a maintained-document
//! link cannot be resolved two different ways.
//!
//! Ported from `scripts/doc_tools/{inventory,markdown,links,github_slugger}.py`
//! (#684). The Python modules remain only while `docs examples` and
//! `docs impact` are still Python; nothing in this path needs an interpreter.

pub mod check;
pub mod command;
pub mod inventory;
pub mod markdown;
pub mod slugger;
pub mod target;
#[cfg(test)]
mod tests;

pub use command::{LinksError, Mode, run};
