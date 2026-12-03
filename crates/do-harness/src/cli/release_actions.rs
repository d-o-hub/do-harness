//! Release subcommand action definitions.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueHint};

use crate::report::Format;

/// Available `release` actions.
#[derive(Debug, Subcommand)]
pub enum ReleaseAction {
    /// Compose, validate, and seed the `GitHub` Release body.
    Notes {
        #[command(subcommand)]
        action: NotesAction,
    },
    /// The derivation report for this checkout, as text: the workspace
    /// version, the newest release tag, the commits since it, what they
    /// classify as, and the bump they imply.
    Status {
        /// Revision to derive from (default: `HEAD`).
        #[arg(long, value_name = "REV", default_value = "HEAD")]
        r#ref: String,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// The same derivation for automation: the report as `key=value` lines or,
    /// with `--format json`, one JSON object. `bump` is one of
    /// `major|minor|patch` (the commits since the last tag warrant a release),
    /// `pending` (main carries a version with no tag: the missing step is a
    /// tag), `held-rename` (a shipped-surface rename waits for confirmation),
    /// `pending-release` (the basis tag has no published release), or `none`.
    Next {
        /// Revision to derive from (default: `HEAD`).
        #[arg(long, value_name = "REV", default_value = "HEAD")]
        r#ref: String,
        /// Tags with a *published* release, comma-separated. Absent means
        /// "not told" and leaves the derivation as it was; present but empty
        /// means "nothing has published" and blocks every bump.
        #[arg(long, value_name = "TAG[,TAG]")]
        published: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
}

/// Available `release notes` actions.
#[derive(Debug, Subcommand)]
pub enum NotesAction {
    /// Compose the release body: a curated header, the Consumer Impact
    /// Matrix, the artifact-version table, and the conventional-commit
    /// regrouped changelog. Hermetic: every input is a file.
    Compose {
        /// Release tag (e.g. `v1.2.3`).
        #[arg(long, value_name = "TAG")]
        tag: String,
        /// `GitHub`'s generated release notes for the range.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        generated: PathBuf,
        /// Composed output file.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        out: PathBuf,
        /// Curated header (default: `docs/releases/<tag>.md`, else the template).
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        curated: Option<PathBuf>,
        /// Consumer Impact Matrix section, heading included.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        impact: Option<PathBuf>,
        /// Artifact-version rows as a JSON array of `{ "name": ..., "version": ... }`.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        artifacts: Option<PathBuf>,
    },
    /// Fail unless the release body carries the sections a reader needs.
    Check {
        /// Release tag (e.g. `v1.2.3`).
        #[arg(long, value_name = "TAG")]
        tag: String,
        /// Composed release notes to validate.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        file: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Write the curated-header stub for one release, byte-identical to the
    /// template; an existing file is never overwritten.
    Seed {
        /// Release tag (e.g. `v1.2.3`).
        #[arg(value_name = "TAG")]
        tag: String,
        /// Stub destination (default: `docs/releases/<tag>.md`).
        #[arg(value_name = "FILE", value_hint = ValueHint::FilePath)]
        out: Option<PathBuf>,
    },
    /// Hermetic can-fail proofs: composition, regrouping, and every refusal.
    SelfTest {
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
}

/// Arguments for `do-harness release` with no action selected.
#[derive(Debug, Args)]
pub struct ReleaseArgs {
    /// Selected release action.
    #[command(subcommand)]
    pub action: ReleaseAction,
}
