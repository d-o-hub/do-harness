//! Per-stage reconciliation of one journal record against remote state (#881).
//!
//! Each function answers one question: does the observed remote state prove this
//! stage, contradict it, or prove nothing? Contradiction is always reported as a
//! conflict rather than a failure to compare, because a conflict is what stops a
//! recovery.

use crate::release::journal::{Journal, Mode, StageId, StageRecord, StageStatus};

use super::observation::Observation;
use super::{StageOutcome, Verdict};

pub(super) fn evaluate(
    journal: &Journal,
    stage: &StageRecord,
    observed: &Observation,
) -> StageOutcome {
    let outcome = |verdict, detail: String| StageOutcome {
        stage: stage.stage,
        verdict,
        detail,
    };
    match stage.stage {
        StageId::Preflight | StageId::Build | StageId::ConsumerCheck => {
            outcome(journal_verdict(stage.status), journal_detail(stage))
        }
        StageId::TagVerification => match observed.tag_target_sha.as_deref() {
            None => outcome(
                Verdict::Unknown,
                "the observation does not name the tag's target commit".to_owned(),
            ),
            Some(sha) if sha == journal.scope.release_sha => outcome(
                Verdict::Confirmed,
                format!("the tag points at the journal's release commit {sha}"),
            ),
            Some(sha) => outcome(
                Verdict::Conflict,
                format!(
                    "the tag points at {sha}, the journal's release commit is {}",
                    journal.scope.release_sha
                ),
            ),
        },
        StageId::CratePublication | StageId::RegistryCheck => reconcile_crates(stage, observed),
        StageId::ReleaseAssets => reconcile_assets(stage, observed),
        StageId::NpmPlatform | StageId::NpmMeta => reconcile_npm(stage, observed),
        StageId::Receipt => reconcile_receipt(journal, stage, observed),
    }
}

/// A record with no expected identity cannot be proved by remote state; it can
/// still be reported as the failure it claims to be.
fn unverifiable(status: StageStatus) -> Verdict {
    if status == StageStatus::Verified {
        Verdict::Unknown
    } else {
        journal_verdict(status)
    }
}

fn journal_verdict(status: StageStatus) -> Verdict {
    match status {
        StageStatus::Verified => Verdict::Confirmed,
        StageStatus::Skipped => Verdict::Skipped,
        StageStatus::Failed => Verdict::Failed,
        StageStatus::Pending => Verdict::Pending,
        StageStatus::Unknown => Verdict::Unknown,
    }
}

/// The recorded reason, bracketed for a detail line, or nothing.
fn reason_clause(stage: &StageRecord) -> String {
    stage
        .reason
        .as_ref()
        .map_or_else(String::new, |reason| format!(" ({reason})"))
}

fn journal_detail(stage: &StageRecord) -> String {
    match &stage.reason {
        Some(reason) => format!("the journal recorded {}: {reason}", stage.status.as_str()),
        None => format!("the journal recorded {}", stage.status.as_str()),
    }
}

fn reconcile_crates(stage: &StageRecord, observed: &Observation) -> StageOutcome {
    let outcome = |verdict, detail: String| StageOutcome {
        stage: stage.stage,
        verdict,
        detail,
    };
    if stage.expected.is_empty() {
        return outcome(
            unverifiable(stage.status),
            format!(
                "the stage records `{}`{} but names no expected crate, so registry state cannot \
                 confirm it",
                stage.status.as_str(),
                reason_clause(stage)
            ),
        );
    }
    let mut pending = Vec::new();
    for (name, version) in &stage.expected {
        match observed.crates.iter().find(|krate| &krate.name == name) {
            None => pending.push(format!("`{name} {version}` is not visible")),
            Some(krate) if &krate.version != version => {
                return outcome(
                    Verdict::Conflict,
                    format!(
                        "the registry serves `{name} {}`, the release publishes `{version}` — a \
                         published version is immutable",
                        krate.version
                    ),
                );
            }
            Some(krate) => {
                if let (Some(expected), Some(actual)) =
                    (stage.digests.get(name), krate.checksum.as_deref())
                {
                    let (expected, actual) = (normalize(expected), normalize(actual));
                    if expected != actual {
                        return outcome(
                            Verdict::Conflict,
                            format!(
                                "`{name}` carries {actual}, the journal expected {expected} — a \
                                 digest mismatch stops the recovery"
                            ),
                        );
                    }
                }
            }
        }
    }
    if !pending.is_empty() {
        return outcome(Verdict::Pending, pending.join("; "));
    }
    let detail = if stage.status == StageStatus::Failed {
        format!(
            "every expected crate is published although the journal recorded {}: registry \
             evidence wins",
            stage.status.as_str()
        )
    } else {
        format!(
            "every expected crate is published at {}",
            stage.expected.len()
        )
    };
    outcome(Verdict::Confirmed, detail)
}

fn reconcile_assets(stage: &StageRecord, observed: &Observation) -> StageOutcome {
    let outcome = |verdict, detail: String| StageOutcome {
        stage: stage.stage,
        verdict,
        detail,
    };
    if stage.expected.is_empty() {
        return outcome(
            unverifiable(stage.status),
            format!(
                "the stage records `{}`{} but names no expected asset, so release state cannot \
                 confirm it",
                stage.status.as_str(),
                reason_clause(stage)
            ),
        );
    }
    let Some(release) = &observed.release else {
        return outcome(
            Verdict::Pending,
            "no GitHub Release exists for the tag".to_owned(),
        );
    };
    if !release.immutable {
        return outcome(
            Verdict::Unknown,
            "the release is mutable, so its assets are not proof; enable release immutability \
             before treating them as evidence"
                .to_owned(),
        );
    }
    let mut pending = Vec::new();
    for (name, expected) in &stage.expected {
        match release.assets.iter().find(|asset| &asset.name == name) {
            None => pending.push(format!("asset `{name}` is not on the release")),
            Some(asset) => match asset.digest.as_deref() {
                None => {
                    return outcome(
                        Verdict::Unknown,
                        format!("asset `{name}` carries no digest, so it proves nothing"),
                    );
                }
                Some(digest) if normalize(digest) != normalize(expected) => {
                    return outcome(
                        Verdict::Conflict,
                        format!(
                            "asset `{name}` carries {}, the journal expected {} — a mismatched \
                             asset stops the recovery",
                            normalize(digest),
                            normalize(expected)
                        ),
                    );
                }
                Some(_) => {}
            },
        }
    }
    if !pending.is_empty() {
        return outcome(Verdict::Pending, pending.join("; "));
    }
    outcome(
        Verdict::Confirmed,
        format!(
            "the immutable release carries every expected asset ({})",
            stage.expected.len()
        ),
    )
}

fn reconcile_npm(stage: &StageRecord, observed: &Observation) -> StageOutcome {
    let outcome = |verdict, detail: String| StageOutcome {
        stage: stage.stage,
        verdict,
        detail,
    };
    if stage.expected.is_empty() {
        return outcome(
            unverifiable(stage.status),
            format!(
                "the stage records `{}`{} but names no expected package, so registry state cannot \
                 confirm it",
                stage.status.as_str(),
                reason_clause(stage)
            ),
        );
    }
    let mut pending = Vec::new();
    for (name, version) in &stage.expected {
        match observed.npm.iter().find(|package| &package.name == name) {
            None => pending.push(format!("`{name} {version}` is not visible")),
            Some(package) if &package.version != version => {
                return outcome(
                    Verdict::Conflict,
                    format!(
                        "the registry serves `{name} {}`, the release publishes `{version}`",
                        package.version
                    ),
                );
            }
            Some(_) => {}
        }
    }
    if !pending.is_empty() {
        return outcome(Verdict::Pending, pending.join("; "));
    }
    outcome(
        Verdict::Confirmed,
        format!(
            "every expected package is published ({})",
            stage.expected.len()
        ),
    )
}

fn reconcile_receipt(
    journal: &Journal,
    stage: &StageRecord,
    observed: &Observation,
) -> StageOutcome {
    let outcome = |verdict, detail: String| StageOutcome {
        stage: stage.stage,
        verdict,
        detail,
    };
    let Some(receipt) = &observed.receipt else {
        return outcome(
            Verdict::Pending,
            "the completion receipt is not posted".to_owned(),
        );
    };
    if journal.scope.mode == Mode::DryRun {
        return outcome(
            Verdict::Conflict,
            "a dry run cannot carry a completion receipt".to_owned(),
        );
    }
    let expected = format!("release/verified/{}", journal.scope.tag);
    if receipt.context != expected {
        return outcome(
            Verdict::Conflict,
            format!(
                "the receipt context is `{}`, the release expects `{expected}`",
                receipt.context
            ),
        );
    }
    if receipt.sha != journal.scope.release_sha {
        return outcome(
            Verdict::Conflict,
            format!(
                "the receipt is bound to {}, the journal's release commit is {}",
                receipt.sha, journal.scope.release_sha
            ),
        );
    }
    let receipt_state = receipt.state.as_deref().unwrap_or("success");
    if receipt_state != "success" {
        return outcome(
            Verdict::Pending,
            format!("the receipt state is `{receipt_state}`"),
        );
    }
    outcome(
        Verdict::Confirmed,
        format!("`{expected}` is posted on {}", journal.scope.release_sha),
    )
}

fn normalize(digest: &str) -> String {
    digest
        .strip_prefix("sha256:")
        .unwrap_or(digest)
        .to_ascii_lowercase()
}
