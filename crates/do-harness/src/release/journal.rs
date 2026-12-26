//! The release publication journal (#881): a versioned, bounded record of what
//! one release run attempted, verified, or left pending.
//!
//! A failed run can leave crates.io, the `GitHub` Release and npm at different
//! stages, and the final SHA-bound completion receipt only says whether the
//! whole release finished. The journal is the missing middle: one record per
//! publication stage, scoped to the repository, the tag, the resolved release
//! commit, the workflow run and the attempt, so a rerun can tell an unpublished
//! stage from a published one without parsing workflow logs.
//!
//! It is deliberately not an authority. A journal is written by the run that
//! attempted the work, which makes every field in it a *claim*; `release
//! recovery` reconciles those claims against remote state and never publishes
//! from them. The contract here is therefore bounded and strict: unknown fields
//! are refused, text and entry counts are capped, a verified stage must carry
//! evidence, publication order is preserved, and a failure reason is redacted
//! before it is written.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// Journal schema version this binary reads and writes.
pub const JOURNAL_SCHEMA_VERSION: u32 = 1;
/// Largest journal file accepted, in bytes.
pub const MAX_JOURNAL_BYTES: usize = 96 * 1024;
/// Largest number of entries one evidence map may hold.
pub const MAX_FIELDS: usize = 12;
/// Longest key or value one evidence entry may carry.
pub const MAX_TEXT: usize = 200;
/// Largest attempt number a scope may carry.
pub const MAX_ATTEMPT: u32 = 99;
/// Replacement written where a secret-like value was removed.
pub const REDACTED: &str = "[redacted]";

/// Token prefixes and headers that must never survive in a journal.
const SECRET_MARKERS: [&str; 6] = ["ghp_", "gho_", "ghs_", "github_pat_", "npm_", "Bearer"];

/// The ordered publication stages a release run records.
///
/// The declaration order *is* publication order: a later stage may only be
/// verified when every earlier stage is, which is what makes the journal a
/// sequence rather than a bag of facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum StageId {
    /// The payload was verified and the tree was clean.
    Preflight,
    /// Every build target produced its artifact.
    Build,
    /// The tag points at the resolved release commit.
    TagVerification,
    /// The crates are published at the release version.
    CratePublication,
    /// The registry serves the published crate versions.
    RegistryCheck,
    /// The `GitHub` Release carries the expected immutable assets.
    ReleaseAssets,
    /// Every npm platform package is published.
    NpmPlatform,
    /// The npm meta package is published.
    NpmMeta,
    /// The published artifacts were proved from the consumer's side.
    ConsumerCheck,
    /// The SHA-bound completion receipt exists.
    Receipt,
}

impl StageId {
    /// Every stage in publication order.
    pub const ALL: [Self; 10] = [
        Self::Preflight,
        Self::Build,
        Self::TagVerification,
        Self::CratePublication,
        Self::RegistryCheck,
        Self::ReleaseAssets,
        Self::NpmPlatform,
        Self::NpmMeta,
        Self::ConsumerCheck,
        Self::Receipt,
    ];

    /// Wire name of this stage.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preflight => "preflight",
            Self::Build => "build",
            Self::TagVerification => "tag-verification",
            Self::CratePublication => "crate-publication",
            Self::RegistryCheck => "registry-check",
            Self::ReleaseAssets => "release-assets",
            Self::NpmPlatform => "npm-platform",
            Self::NpmMeta => "npm-meta",
            Self::ConsumerCheck => "consumer-check",
            Self::Receipt => "receipt",
        }
    }
}

/// What the run observed about one stage when it recorded it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum StageStatus {
    /// Attempted; the run ended before the outcome was known.
    Pending,
    /// Attempted and proved.
    Verified,
    /// Attempted and failed.
    Failed,
    /// Not attempted, for the recorded reason.
    Skipped,
    /// The run could not tell.
    Unknown,
}

impl StageStatus {
    /// Wire name of this status.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Verified => "verified",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Unknown => "unknown",
        }
    }
}

/// How the run that wrote the journal was triggered.
///
/// A dry run is a mode, not a footnote: `release recovery` refuses to read a
/// completion claim out of one, because a pipeline that never published
/// anything can still have exercised every stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// A `v*` tag push published this commit.
    Tagged,
    /// A dispatch that tags the candidate itself.
    Candidate,
    /// A dispatch that re-runs an existing tag.
    Recovery,
    /// Nothing was published and nothing may be.
    DryRun,
}

impl Mode {
    /// Wire name of this mode.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tagged => "tagged",
            Self::Candidate => "candidate",
            Self::Recovery => "recovery",
            Self::DryRun => "dry-run",
        }
    }
}

/// What one journal describes: one attempt of one workflow run at one tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    /// `owner/repo` the release belongs to.
    pub repository: String,
    /// Release tag (`v1.2.3`).
    pub tag: String,
    /// The resolved release commit, not the dispatched one.
    pub release_sha: String,
    /// Workflow run that recorded the journal, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_run: Option<u64>,
    /// Attempt number within that run, counted from 1.
    pub attempt: u32,
    /// How the run was triggered.
    pub mode: Mode,
}

/// One recorded stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageRecord {
    /// Which stage this record describes.
    pub stage: StageId,
    /// What the run observed.
    pub status: StageStatus,
    /// When the stage started, RFC 3339 UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    /// When the stage ended, RFC 3339 UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    /// The identities the stage is expected to produce, keyed by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expected: BTreeMap<String, String>,
    /// Digests the stage produced, keyed by artifact name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub digests: BTreeMap<String, String>,
    /// What the stage observed, keyed by evidence name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub evidence: BTreeMap<String, String>,
    /// Why the stage failed or was skipped, with secrets removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// One versioned journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    /// Schema version; a reader refuses one it does not implement.
    pub schema_version: u32,
    /// What this journal describes.
    pub scope: Scope,
    /// Recorded stages, in publication order and never repeated.
    pub stages: Vec<StageRecord>,
}

impl Journal {
    /// Creates an empty journal for one attempt.
    ///
    /// # Errors
    ///
    /// Returns the scope's validation failure, so a malformed scope is refused
    /// before a file exists.
    pub fn new(scope: Scope) -> Result<Self> {
        let journal = Self {
            schema_version: JOURNAL_SCHEMA_VERSION,
            scope,
            stages: Vec::new(),
        };
        journal.validate()?;
        Ok(journal)
    }

    /// Reads a journal, refusing one larger than the bound.
    ///
    /// # Errors
    ///
    /// Fails on an unreadable file, a file past [`MAX_JOURNAL_BYTES`], invalid
    /// JSON, an unknown field, and any contract violation [`Self::validate`]
    /// reports.
    pub fn load(path: &Path) -> Result<Self> {
        let metadata = std::fs::metadata(path)
            .with_context(|| format!("failed to read the journal at {}", path.display()))?;
        let size = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
        ensure!(
            size <= MAX_JOURNAL_BYTES,
            "the journal at {} is {size} bytes; the contract caps one at {MAX_JOURNAL_BYTES}",
            path.display()
        );
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read the journal at {}", path.display()))?;
        let journal: Self = serde_json::from_str(&text)
            .with_context(|| format!("{} is not a valid release journal", path.display()))?;
        journal.validate()?;
        Ok(journal)
    }

    /// Writes the journal as canonical JSON.
    ///
    /// # Errors
    ///
    /// Returns the validation failure, an unserializable value, or the write
    /// error.
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).with_context(|| {
                    format!(
                        "failed to create the journal directory {}",
                        parent.display()
                    )
                })?;
            }
        }
        let mut text = serde_json::to_string_pretty(self)
            .context("failed to serialize the release journal")?;
        text.push('\n');
        std::fs::write(path, text)
            .with_context(|| format!("failed to write the journal to {}", path.display()))
    }

    /// Records one stage, replacing an earlier record of the same stage.
    ///
    /// # Errors
    ///
    /// Refuses to downgrade a verified stage, to record a stage for another
    /// scope, and to break the contract [`Self::validate`] enforces.
    pub fn record(&mut self, stage: StageRecord) -> Result<()> {
        if let Some(previous) = self
            .stages
            .iter()
            .find(|recorded| recorded.stage == stage.stage)
        {
            ensure!(
                !(previous.status == StageStatus::Verified
                    && stage.status != StageStatus::Verified),
                "stage `{}` is already verified in this journal; a verified stage is never \
                 downgraded",
                stage.stage.as_str()
            );
            self.stages.retain(|recorded| recorded.stage != stage.stage);
        }
        self.stages.push(stage);
        self.stages.sort_by_key(|recorded| recorded.stage);
        self.validate()
    }

    /// The record for one stage, when the journal has one.
    #[must_use]
    pub fn stage(&self, id: StageId) -> Option<&StageRecord> {
        self.stages.iter().find(|recorded| recorded.stage == id)
    }

    /// Enforces the whole contract.
    ///
    /// # Errors
    ///
    /// Names the field that violates the contract: the schema version, the
    /// scope shape, the stage count, ordering and uniqueness, evidence bounds,
    /// digests, timestamps, a verified stage without proof, a failed stage
    /// without a reason, and a secret that survived redaction.
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == JOURNAL_SCHEMA_VERSION,
            "the journal declares schema version {}; this binary reads \
             {JOURNAL_SCHEMA_VERSION}",
            self.schema_version
        );
        self.scope.validate()?;
        ensure!(
            self.stages.len() <= StageId::ALL.len(),
            "the journal records {} stages; at most {} exist",
            self.stages.len(),
            StageId::ALL.len()
        );
        let mut previous: Option<StageId> = None;
        for recorded in &self.stages {
            if let Some(earlier) = previous {
                ensure!(
                    recorded.stage > earlier,
                    "the journal records `{}` after `{}`; stages are stored once, in \
                     publication order",
                    recorded.stage.as_str(),
                    earlier.as_str()
                );
            }
            previous = Some(recorded.stage);
            recorded.validate()?;
        }
        self.require_order()?;
        Ok(())
    }

    /// A verified stage may not follow one that is not verified or skipped.
    fn require_order(&self) -> Result<()> {
        let mut unproved: Option<StageId> = None;
        for recorded in &self.stages {
            match recorded.status {
                StageStatus::Verified => {
                    if let Some(earlier) = unproved {
                        bail!(
                            "stage `{}` is verified although the earlier stage `{}` is not; a \
                             release publishes in order and the journal records that order",
                            recorded.stage.as_str(),
                            earlier.as_str()
                        );
                    }
                }
                StageStatus::Skipped => {}
                StageStatus::Pending | StageStatus::Failed | StageStatus::Unknown => {
                    unproved.get_or_insert(recorded.stage);
                }
            }
        }
        Ok(())
    }

    /// A one-line summary: the stages, and the first one that is not verified.
    #[must_use]
    pub fn summary(&self) -> String {
        let verified = self
            .stages
            .iter()
            .filter(|recorded| recorded.status == StageStatus::Verified)
            .count();
        let first = self.first_unverified();
        format!(
            "schema={} repository={} tag={} release_sha={} attempt={} mode={} stages={} \
             verified={} first_unverified={}",
            self.schema_version,
            self.scope.repository,
            self.scope.tag,
            self.scope.release_sha,
            self.scope.attempt,
            self.scope.mode.as_str(),
            self.stages.len(),
            verified,
            first.map_or("none", StageId::as_str)
        )
    }

    /// The earliest stage in publication order that is not verified.
    #[must_use]
    pub fn first_unverified(&self) -> Option<StageId> {
        StageId::ALL.into_iter().find(|id| {
            self.stage(*id)
                .is_none_or(|recorded| recorded.status != StageStatus::Verified)
        })
    }
}

mod check;
mod fields;

pub use fields::{contains_secret, is_digest, is_repository, is_sha, is_tag, parse_fields, redact};

/// The current UTC time as an RFC 3339 timestamp with second precision.
#[must_use]
pub fn now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        });
    timestamp_of(seconds)
}

/// Formats Unix seconds as `YYYY-MM-DDTHH:MM:SSZ`.
#[must_use]
pub fn timestamp_of(seconds: i64) -> String {
    let (year, month, day) = crate::events::civil_from_unix(seconds);
    let second_of_day = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        second_of_day / 3_600,
        (second_of_day % 3_600) / 60,
        second_of_day % 60
    )
}

#[cfg(test)]
#[path = "journal_tests.rs"]
mod tests;
