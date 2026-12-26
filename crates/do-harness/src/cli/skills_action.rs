//! The `do-harness skills` action enum.
//!
//! Split out of `cli/actions.rs`, which crossed the modularity cap when
//! `drift` gained a `--strict` switch and its manifest example; the enum is
//! re-exported from its old path so no caller changes.

use std::path::PathBuf;

use clap::{Subcommand, ValueHint};

use crate::report::Format;

/// Manifest shape `skills drift --help` prints next to the flags.
///
/// The digest rule is the one the check enforces: `sha256` over one record per
/// file, so a manifest author has the whole format without leaving `--help`.
pub const DRIFT_HELP: &str = "Manifest format (.agents/skills-manifest.toml):

  [[skills]]
  name = \"private-data\"
  path = \".agents/skills/private-data\"
  upstream = \"OWNER/REPO\"
  commit = \"<40-hex commit>\"   # provenance anchor
  content_sha256 = \"<64-hex>\"  # digest of the managed tree

Without a manifest the check reports \"nothing to check\" and exits 0;
--strict turns that absence into a usage error (exit 2).";

/// Available progressive-disclosure skill actions.
#[derive(Debug, Subcommand)]
pub enum SkillsAction {
    /// Rank skills by relevance to a query using metadata only.
    Suggest {
        /// Task description to match against skill metadata.
        #[arg(long, value_name = "TEXT")]
        query: String,
        /// Maximum number of candidates to return.
        #[arg(long, default_value_t = 5, value_name = "N")]
        limit: usize,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Check manifest-managed shared skills against their pinned digests.
    #[command(after_help = DRIFT_HELP)]
    Drift {
        /// Manifest to read; defaults to `.agents/skills-manifest.toml`.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        manifest: Option<PathBuf>,
        /// Fail (exit 2) when no manifest exists instead of passing with
        /// "nothing to check".
        #[arg(long)]
        strict: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Check that `docs/skills.md` documents exactly the skills in the tree
    /// and that relative links in skill entry points resolve; `--fix` rebuilds
    /// the catalog table.
    Docs {
        /// Rebuild the catalog table from skill frontmatter, keeping stated
        /// purposes and leaving new rows empty for the author to fill.
        #[arg(long)]
        fix: bool,
        /// Validate documented `do-harness` invocations against the compiled
        /// Clap tree. Covers skill files, their referenced examples, and
        /// reverse completeness for `docs/cli.md`.
        #[arg(long)]
        commands: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Replace only the installed skill-creator structure validator.
    RefreshValidator,
}
