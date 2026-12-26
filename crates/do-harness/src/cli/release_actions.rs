//! Release subcommand action definitions.

use std::path::PathBuf;

use clap::{ArgAction, Args, Subcommand, ValueHint};

use crate::release::journal::{Mode, StageId, StageStatus};
use crate::release::recovery::DEFAULT_MAX_ATTEMPTS;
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
    /// Record and validate the publication journal: one bounded record per
    /// stage, scoped to the repository, tag, release commit, run, and attempt.
    Journal {
        #[command(subcommand)]
        action: JournalAction,
    },
    /// Reconcile a journal against the remote state a caller observed, read-only.
    /// It names the first unverified stage and never authorizes a publication.
    Recovery {
        /// The journal the run recorded. A path that does not exist means "no
        /// journal data", which reads as unknown rather than as proof.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        journal: PathBuf,
        /// The authoritative remote state, as one JSON observation.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        observed: PathBuf,
        /// Attempt bound a retry proposal may not exceed.
        #[arg(long, value_name = "N", default_value_t = DEFAULT_MAX_ATTEMPTS)]
        max_attempts: u32,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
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

/// Available `release journal` actions.
///
/// The `Record` arm carries every scope and evidence flag a stage can need, so
/// it is much larger than `Check`; the enum is built once per process and never
/// held in a collection, which is why the size difference costs nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Subcommand)]
pub enum JournalAction {
    /// Record one stage, creating the journal when the file does not exist yet.
    /// A later record for the same stage replaces the earlier one and never
    /// downgrades a verified stage; a failure reason is redacted before it is
    /// written.
    Record {
        /// Journal file to create or update.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        file: PathBuf,
        /// The stage this record describes.
        #[arg(long, value_enum, value_name = "STAGE")]
        stage: StageId,
        /// What the run observed about the stage.
        #[arg(long, value_enum, value_name = "STATUS")]
        status: StageStatus,
        /// `owner/repo` the release belongs to. Required when the journal is new;
        /// a different value than the existing journal carries is refused.
        #[arg(long, value_name = "OWNER/REPO")]
        repository: Option<String>,
        /// Release tag. Required when the journal is new.
        #[arg(long, value_name = "TAG")]
        tag: Option<String>,
        /// Resolved release commit. Required when the journal is new.
        #[arg(long, value_name = "SHA")]
        sha: Option<String>,
        /// Workflow run that recorded the journal.
        #[arg(long, value_name = "ID")]
        run: Option<u64>,
        /// Attempt number within that run (default: 1 for a new journal, the
        /// recorded attempt for an existing one).
        #[arg(long, value_name = "N")]
        attempt: Option<u32>,
        /// How the run was triggered. Required when the journal is new: a dry run
        /// is a mode, never a footnote.
        #[arg(long, value_enum, value_name = "MODE")]
        mode: Option<Mode>,
        /// An identity the stage is expected to produce, as `KEY=VALUE`.
        /// Repeatable, bounded to 12 per stage.
        #[arg(long, value_name = "KEY=VALUE", action = ArgAction::Append)]
        expected: Vec<String>,
        /// A digest the stage produced, as `ARTIFACT=SHA256`.
        /// Repeatable, bounded to 12 per stage.
        #[arg(long, value_name = "ARTIFACT=DIGEST", action = ArgAction::Append)]
        digest: Vec<String>,
        /// What the stage observed, as `KEY=VALUE`. Repeatable.
        #[arg(long, value_name = "KEY=VALUE", action = ArgAction::Append)]
        evidence: Vec<String>,
        /// Why the stage failed or was skipped; secrets are redacted.
        #[arg(long, value_name = "TEXT")]
        reason: Option<String>,
        /// When the stage started, RFC 3339 UTC.
        #[arg(long, value_name = "TIMESTAMP")]
        started_at: Option<String>,
        /// When the stage ended, RFC 3339 UTC.
        #[arg(long, value_name = "TIMESTAMP")]
        finished_at: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Validate a journal against the contract and print its summary.
    Check {
        /// Journal file to validate.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        file: PathBuf,
        /// Output format: `json` prints the whole journal.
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
