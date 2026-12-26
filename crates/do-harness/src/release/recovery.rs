//! Read-only reconciliation of a partial release (#881).
//!
//! A journal says what a run *claims* it did. This module answers the question a
//! recovery actually has: given the authoritative remote state, which stages
//! are proved, which are still missing, and what is the first one a rerun should
//! pick up — without writing anything and without ever authorizing publication
//! from the journal alone.
//!
//! Two inputs, both files: the journal the run recorded, and an observation the
//! caller collected from the authoritative sources (`gh api` for the tag and the
//! Release, the crate registry API, the npm registry, and the commit statuses).
//! The observation is deliberately the caller's job: the workflow owns the
//! network I/O, the binary stays offline and therefore testable, and a review
//! can re-read exactly what was compared.
//!
//! The refusals are the point. A tag target that is not the journal's release
//! commit, a registry version that differs from the expected one, an asset
//! digest that does not match, or a receipt bound to another commit all stop the
//! recovery: the journal is evidence of intent, never of fact, and the one thing
//! a partial-release repair must never do is write twice or move a tag.

use std::path::Path;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::journal::{Journal, Mode, StageId};
use stages::evaluate;

pub mod observation;
mod stages;

pub use observation::Observation;

/// Retry attempts a recovery proposes when the caller does not say otherwise.
pub const DEFAULT_MAX_ATTEMPTS: u32 = 3;

/// What one stage looks like once the observation is taken into account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// Remote state proves the stage happened.
    Confirmed,
    /// Remote state proves nothing yet, and nothing contradicts it.
    Pending,
    /// The run recorded a failure for this stage.
    Failed,
    /// Remote state contradicts the journal.
    Conflict,
    /// There is not enough proof either way.
    Unknown,
    /// The stage does not apply to this release.
    Skipped,
}

impl Verdict {
    /// Wire name of this verdict.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Pending => "pending",
            Self::Failed => "failed",
            Self::Conflict => "conflict",
            Self::Unknown => "unknown",
            Self::Skipped => "skipped",
        }
    }

    /// True when remote state proves the stage, or the stage does not apply.
    #[must_use]
    pub fn is_proved(self) -> bool {
        matches!(self, Self::Confirmed | Self::Skipped)
    }
}

/// One stage's reconciled outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StageOutcome {
    /// The stage this outcome describes.
    pub stage: StageId,
    /// What the reconciliation concluded.
    pub verdict: Verdict,
    /// The evidence, or the reason it is missing.
    pub detail: String,
}

/// What a recovery should do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decision {
    /// Every stage is proved: the release is complete.
    Complete,
    /// The first unverified stage is merely invisible, and attempts remain.
    Retry,
    /// The stage failed: the documented repair is a forward fix, never a silent retry.
    ForwardFix,
    /// Remote state contradicts the journal, or proves nothing: stop.
    Stop,
}

impl Decision {
    /// Wire name of this decision.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Retry => "retry",
            Self::ForwardFix => "forward-fix",
            Self::Stop => "stop",
        }
    }
}

/// The whole read-only recovery summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// `owner/repo` the report is about.
    pub repository: String,
    /// Release tag the report is about.
    pub tag: String,
    /// Release commit the journal names, or the empty string without a journal.
    pub release_sha: String,
    /// How the journal's run was triggered.
    pub mode: String,
    /// Attempt the journal describes.
    pub attempt: u32,
    /// Every stage, in publication order.
    pub stages: Vec<StageOutcome>,
    /// The earliest stage that is not proved.
    pub first_unverified: Option<StageId>,
    /// What to do next.
    pub decision: Decision,
    /// Whether a rerun may retry from `first_unverified`.
    pub retry_allowed: bool,
    /// Attempts already spent.
    pub attempts_used: u32,
    /// Attempt bound this reconciliation applied.
    pub max_attempts: u32,
    /// Whether the release is complete, which needs a proved receipt.
    pub completion: bool,
    /// Always false: this command never authorizes a publication.
    pub authorizes_publication: bool,
    /// Conflicts and qualifications a reader must see.
    pub notes: Vec<String>,
}

impl Report {
    /// Renders the report as `key=value` lines or one JSON object.
    #[must_use]
    pub fn render(&self, format: crate::report::Format) -> String {
        match format {
            crate::report::Format::Json => {
                let mut text = serde_json::to_string_pretty(self).unwrap_or_default();
                text.push('\n');
                text
            }
            crate::report::Format::Text => {
                use std::fmt::Write as _;
                let mut text = String::new();
                let _ = writeln!(text, "repository={}", self.repository);
                let _ = writeln!(text, "tag={}", self.tag);
                let _ = writeln!(text, "release_sha={}", self.release_sha);
                let _ = writeln!(text, "mode={}", self.mode);
                let _ = writeln!(text, "attempt={}", self.attempt);
                for outcome in &self.stages {
                    let _ = writeln!(
                        text,
                        "stage {}={} ({})",
                        outcome.stage.as_str(),
                        outcome.verdict.as_str(),
                        outcome.detail
                    );
                }
                for note in &self.notes {
                    let _ = writeln!(text, "note {note}");
                }
                let _ = writeln!(
                    text,
                    "first_unverified={}",
                    self.first_unverified.map_or("none", StageId::as_str)
                );
                let _ = writeln!(text, "decision={}", self.decision.as_str());
                let _ = writeln!(text, "retry_allowed={}", self.retry_allowed);
                let _ = writeln!(text, "attempts_used={}", self.attempts_used);
                let _ = writeln!(text, "max_attempts={}", self.max_attempts);
                let _ = writeln!(text, "completion={}", self.completion);
                let _ = writeln!(text, "authorizes_publication=false");
                text
            }
        }
    }
}

/// Reconciles a journal against the observed remote state, read-only.
///
/// # Errors
///
/// Fails only when the observation itself is unusable. A contradiction between
/// the journal and remote state is a reported `stop`, not an error, so the
/// summary a caller sees always names the stages it compared.
pub fn reconcile(
    journal: Option<&Journal>,
    observed: &Observation,
    max_attempts: u32,
) -> Result<Report> {
    observed.validate()?;
    ensure!(max_attempts >= 1, "the attempt bound must be at least 1");
    let mut notes = Vec::new();
    let mut report = Report {
        repository: observed.repository.clone(),
        tag: observed.tag.clone(),
        release_sha: journal.map_or_else(String::new, |j| j.scope.release_sha.clone()),
        mode: journal.map_or_else(String::new, |j| j.scope.mode.as_str().to_owned()),
        attempt: journal.map_or(0, |j| j.scope.attempt),
        stages: Vec::new(),
        first_unverified: None,
        decision: Decision::Stop,
        retry_allowed: false,
        attempts_used: journal.map_or(0, |j| j.scope.attempt),
        max_attempts,
        completion: false,
        authorizes_publication: false,
        notes: Vec::new(),
    };

    let Some(journal) = journal else {
        report.stages = StageId::ALL
            .into_iter()
            .map(|stage| StageOutcome {
                stage,
                verdict: Verdict::Unknown,
                detail: "no journal was recorded for this release".to_owned(),
            })
            .collect();
        report.first_unverified = Some(StageId::Preflight);
        report.notes.push(
            "no journal data: every stage is unknown, so nothing is provable and nothing is \
             retried"
                .to_owned(),
        );
        return Ok(report);
    };

    if let Some(conflict) = scope_conflict(journal, observed) {
        report.notes.push(conflict);
        report.stages = StageId::ALL
            .into_iter()
            .map(|stage| StageOutcome {
                stage,
                verdict: Verdict::Conflict,
                detail: "the journal's scope does not match the observed release".to_owned(),
            })
            .collect();
        return Ok(report);
    }

    for stage in StageId::ALL {
        report.stages.push(match journal.stage(stage) {
            Some(recorded) => evaluate(journal, recorded, observed),
            None => StageOutcome {
                stage,
                verdict: Verdict::Unknown,
                detail: "the journal has no record for this stage".to_owned(),
            },
        });
    }

    report.first_unverified = report
        .stages
        .iter()
        .find(|outcome| !outcome.verdict.is_proved())
        .map(|outcome| outcome.stage);

    if journal.scope.mode == Mode::DryRun {
        notes.push(
            "the journal records a dry run: a dry run never publishes and never claims \
             completion"
                .to_owned(),
        );
    }
    let conflicting = report
        .stages
        .iter()
        .filter(|outcome| outcome.verdict == Verdict::Conflict)
        .count();
    if conflicting > 0 {
        notes.push(format!(
            "{conflicting} stage(s) contradict remote state; a conflicting digest, tag target, \
             or receipt stops the recovery and no retry is proposed"
        ));
    }

    report.completion = report.first_unverified.is_none()
        && journal.scope.mode != Mode::DryRun
        && report.stages.iter().any(|outcome| {
            outcome.stage == StageId::Receipt && outcome.verdict == Verdict::Confirmed
        });

    report.decision = decide(&report, journal, conflicting);
    report.retry_allowed = report.decision == Decision::Retry;
    report.notes.extend(notes);
    Ok(report)
}

fn decide(report: &Report, journal: &Journal, conflicting: usize) -> Decision {
    if conflicting > 0 {
        return Decision::Stop;
    }
    if report.completion {
        return Decision::Complete;
    }
    if journal.scope.mode == Mode::DryRun {
        return Decision::Stop;
    }
    let Some(first) = report
        .stages
        .iter()
        .find(|outcome| !outcome.verdict.is_proved())
    else {
        return Decision::Stop;
    };
    match first.verdict {
        Verdict::Pending if journal.scope.attempt < report.max_attempts => Decision::Retry,
        Verdict::Pending | Verdict::Failed => Decision::ForwardFix,
        Verdict::Conflict | Verdict::Unknown | Verdict::Confirmed | Verdict::Skipped => {
            Decision::Stop
        }
    }
}

fn scope_conflict(journal: &Journal, observed: &Observation) -> Option<String> {
    if journal.scope.repository != observed.repository {
        return Some(format!(
            "the journal describes {}, the observation {} — a journal for another repository is \
             not evidence about this release",
            journal.scope.repository, observed.repository
        ));
    }
    if journal.scope.tag != observed.tag {
        return Some(format!(
            "the journal describes {}, the observation {} — a journal for another tag is not \
             evidence about this release",
            journal.scope.tag, observed.tag
        ));
    }
    match observed.tag_target_sha.as_deref() {
        Some(sha) if sha != journal.scope.release_sha => Some(format!(
            "the tag points at {sha}, the journal's release commit is {} — a recovery never moves \
             a tag, so this stops",
            journal.scope.release_sha
        )),
        _ => None,
    }
}

/// Reconciles a journal file against an observation file, or reports the
/// journal as missing when the path does not exist.
///
/// # Errors
///
/// Fails on a malformed journal, a malformed observation, and an attempt bound
/// below 1. A missing journal is not an error: every stage is then unknown.
pub fn reconcile_files(
    journal_path: &Path,
    observation_path: &Path,
    max_attempts: u32,
) -> Result<Report> {
    let journal = if journal_path.exists() {
        Some(Journal::load(journal_path)?)
    } else {
        None
    };
    let observed = Observation::load(observation_path)?;
    reconcile(journal.as_ref(), &observed, max_attempts)
}

#[cfg(test)]
#[path = "recovery_tests.rs"]
mod tests;
