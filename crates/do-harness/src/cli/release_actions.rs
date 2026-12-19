//! Release subcommand action definitions.

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueHint};

use crate::report::Format;

/// Available `release` actions.
#[derive(Debug, Subcommand)]
pub enum ReleaseAction {
    /// Report the version, the newest reachable release tag, the commits since
    /// it, and the bump the policy table derives.
    Status {
        /// Revision to derive from.
        #[arg(long = "ref", value_name = "REV", default_value = "HEAD")]
        reference: String,
        /// Tags that have a published release, comma-separated. A basis tag
        /// missing from this list derives `bump=pending-release` and proposes
        /// no new version. Absent means "not told", which leaves the
        /// derivation as it was.
        #[arg(long, value_name = "TAG[,TAG]")]
        published: Option<String>,
    },
    /// The same derivation as `status`, as `--format text` (the default) or
    /// `--format json` for a caller that parses instead of reads.
    Next {
        /// Revision to derive from.
        #[arg(long = "ref", value_name = "REV", default_value = "HEAD")]
        reference: String,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Tags that have a published release, comma-separated.
        #[arg(long, value_name = "TAG[,TAG]")]
        published: Option<String>,
    },
    /// Report whether a derived bump clears the batch threshold: the gate the
    /// release workflow consumes before it opens a proposal.
    Eligible {
        /// Commits that count toward the batch threshold (`release_worthy` in
        /// `release next`).
        #[arg(value_name = "RELEASE_WORTHY")]
        release_worthy: String,
        /// The derived bump: `major`, `minor`, or `patch`.
        #[arg(value_name = "BUMP")]
        bump: String,
        /// Bypass the batch threshold.
        #[arg(long)]
        force: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Apply a version to every file the `[release]` table declares: the
    /// workspace version, dependency pins, package manifests, install pins, and
    /// the declared lockfile and generated-artifact steps.
    Prepare {
        /// The version to apply (`MAJOR.MINOR.PATCH`).
        ///
        /// Named for the field rather than `version`, which clap's generated
        /// `--version` flag already owns.
        #[arg(id = "prepare-version", value_name = "VERSION")]
        target: String,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Skip the declared lockfile step.
        #[arg(long)]
        no_lock: bool,
        /// Skip the declared generated-artifact step.
        #[arg(long)]
        no_man: bool,
    },
    /// Hermetic can-fail proofs for the derivation, the batch gate, the version
    /// guard, and the sweep: run it in any repository to prove the policy this
    /// binary ships still answers that history. Nothing touches the network or
    /// the checkout.
    SelfTest,
    /// Render the release workflow this repository's own facts call for: the
    /// version source it keeps, the artifacts it builds, and where it publishes.
    /// Detection reads the manifests and refuses, naming what it looked for, when
    /// a fact is missing, so the result carries the adopter's release contract
    /// rather than a copy of this project's.
    Scaffold {
        /// Write the workflow to the destination instead of printing it.
        #[arg(long)]
        write: bool,
        /// Replace a destination whose bytes differ from the rendered workflow.
        /// Without it an edited file is never overwritten.
        #[arg(long, requires = "write")]
        force: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Destination (default: `.github/workflows/release.yml`).
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        out: Option<PathBuf>,
        /// The crate to publish when the repository has several publishable
        /// ones. Without it the crates.io job is left out rather than guessing.
        #[arg(long = "crate", value_name = "NAME")]
        crate_name: Option<String>,
        /// Hermetic can-fail proofs of the detection and the renderer.
        #[arg(long)]
        self_test: bool,
    },
    /// Compose, validate, and seed the `GitHub` Release body.
    Notes {
        #[command(subcommand)]
        action: NotesAction,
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
        /// Curated header (default: `docs/releases/<tag>.md`, then
        /// `.github/release-notes-template.md`, then the embedded template).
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
    /// template: the repository's `.github/release-notes-template.md` when it
    /// exists, otherwise the copy embedded in the binary. An existing file is
    /// never overwritten.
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
