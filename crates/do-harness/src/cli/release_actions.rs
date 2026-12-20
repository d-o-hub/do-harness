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
    /// Compose, validate, and seed the `GitHub` Release body.
    Notes {
        #[command(subcommand)]
        action: NotesAction,
    },
    /// Generate this repository's release workflow from its own characteristics:
    /// the version source, the build targets, and the publish destinations.
    Scaffold {
        /// Overwrite a file whose content differs from the generated one. Without
        /// it an existing file is reported and left alone.
        #[arg(long)]
        force: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// The `[release]` kind that holds the version, when detection finds more
        /// than one source.
        #[arg(long = "version-source", value_name = "KIND")]
        version_source: Option<String>,
        /// A build target, repeated to replace the recommended set.
        #[arg(long = "target", value_name = "TRIPLE")]
        target: Vec<String>,
        /// A publish destination (`github-release`, `crates-io`, `npm`, `pypi`),
        /// repeated to replace the detected set.
        #[arg(long = "publish", value_name = "DEST")]
        publish: Vec<String>,
        /// Hermetic can-fail proofs for detection, rendering, and the write rules.
        /// Nothing touches the network or the checkout.
        #[arg(long = "self-test")]
        self_test: bool,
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
