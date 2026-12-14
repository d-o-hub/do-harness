//! The `loc --help` footer: the defaults and the `[loc]` table shape.
//!
//! Split out of `cli/actions.rs`, which is at the modularity cap; the text is
//! rendered by clap, so it lives next to the command definitions rather than in
//! the measurement module.

/// Defaults `do-harness loc --help` prints below the flags.
///
/// The scope is resolved from four sources (CLI flags, the `[loc]` table, the
/// `loc` sensor's `argv`, then the language default), and a tree laid out
/// differently than the defaults needs to know which one it is measuring.
pub const LOC_HELP: &str =
    "Defaults (first match wins: flags, [loc] table, loc sensor argv, language):

  rust              roots src, crates               extensions rs
  node, web         roots packages, apps, src, crates extensions ts, tsx, js, jsx, rs
  generic           roots packages, apps, src, crates extensions ts, tsx, js, jsx, rs, py, css

Declare a scope once in do-harness.toml instead of repeating flags:

  [loc]
  roots = [\"cli\", \"web\", \"scripts\"]
  exts = [\"rs\", \"ts\", \"py\", \"css\"]";
