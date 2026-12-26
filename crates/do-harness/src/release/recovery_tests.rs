//! Offline proofs for the read-only recovery reconciliation (#881).
//!
//! Every case is a pair of committed fixtures — a journal and an observation —
//! so a reviewer can re-read exactly what was compared. Nothing here touches a
//! registry, a tag, or the network: the reconciliation is the whole subject, and
//! the fixture set is the evidence.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use super::*;
use crate::release::journal::{Journal, Mode, StageId};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/release-journal")
}

fn reconcile_pair(journal: &str, observation: &str, max_attempts: u32) -> Report {
    reconcile_files(
        &fixtures().join(journal),
        &fixtures().join(observation),
        max_attempts,
    )
    .unwrap()
}

#[test]
fn a_published_crate_and_a_failed_release_identifies_the_first_unverified_stage() {
    let report = reconcile_pair(
        "journal-partial.json",
        "observation-partial.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    // The GitHub Release job failed, so the repair is a forward fix: a retry is
    // reserved for a stage that is merely invisible.
    assert_eq!(report.decision, Decision::ForwardFix);
    assert_eq!(report.first_unverified, Some(StageId::ReleaseAssets));
    assert!(!report.retry_allowed);
    assert_eq!(report.attempts_used, 1);
    assert!(!report.completion);
    assert!(!report.authorizes_publication);

    // The crates are published, so a rerun must not write them again: both crate
    // stages reconcile from registry evidence, and the journal's own `pending`
    // registry record is overridden by the registry.
    let confirmed: Vec<StageId> = report
        .stages
        .iter()
        .filter(|outcome| outcome.verdict == Verdict::Confirmed)
        .map(|outcome| outcome.stage)
        .collect();
    assert!(confirmed.contains(&StageId::CratePublication));
    assert!(confirmed.contains(&StageId::RegistryCheck));
    assert!(
        !confirmed.contains(&StageId::ReleaseAssets),
        "the release assets were never published"
    );
}

#[test]
fn delayed_registry_visibility_defers_the_retry_to_the_crate_publication() {
    let report = reconcile_pair(
        "journal-partial.json",
        "observation-delayed.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.first_unverified, Some(StageId::CratePublication));
    assert_eq!(report.decision, Decision::Retry);
    assert!(report.retry_allowed);
    let crate_stage = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::CratePublication)
        .unwrap();
    assert_eq!(crate_stage.verdict, Verdict::Pending);
    assert!(
        crate_stage.detail.contains("not visible"),
        "{crate_stage:?}"
    );
}

#[test]
fn partial_npm_publication_keeps_the_published_packages_and_repairs_the_rest() {
    let report = reconcile_pair(
        "journal-partial-npm.json",
        "observation-partial-npm.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.first_unverified, Some(StageId::NpmMeta));
    assert_eq!(report.decision, Decision::ForwardFix);
    assert!(!report.retry_allowed);
    assert!(!report.completion);
    let platform = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::NpmPlatform)
        .unwrap();
    assert_eq!(platform.verdict, Verdict::Confirmed);
    let meta = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::NpmMeta)
        .unwrap();
    assert_eq!(meta.verdict, Verdict::Failed);
    assert!(meta.detail.contains("transparency log"), "{meta:?}");
}

#[test]
fn a_successful_run_produces_one_completion_claim_for_the_release_commit() {
    let report = reconcile_pair(
        "journal-complete.json",
        "observation-complete.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.decision, Decision::Complete);
    assert!(report.completion);
    assert_eq!(report.first_unverified, None);
    assert!(
        report
            .stages
            .iter()
            .all(|outcome| outcome.verdict.is_proved())
    );
    assert!(!report.authorizes_publication);
    let receipt = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::Receipt)
        .unwrap();
    assert_eq!(receipt.verdict, Verdict::Confirmed);
    assert!(
        receipt.detail.contains("release/verified/v1.2.3"),
        "{receipt:?}"
    );
}

#[test]
fn a_forged_journal_cannot_override_the_observed_tag_target() {
    let report = reconcile_pair(
        "journal-forged.json",
        "observation-complete.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.decision, Decision::Stop);
    assert!(!report.completion);
    assert!(!report.retry_allowed);
    assert!(!report.authorizes_publication);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("never moves a tag")),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_mismatched_asset_stops_the_recovery() {
    let report = reconcile_pair(
        "journal-complete.json",
        "observation-mismatched-asset.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.decision, Decision::Stop);
    assert!(!report.completion);
    let assets = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::ReleaseAssets)
        .unwrap();
    assert_eq!(assets.verdict, Verdict::Conflict);
    assert!(assets.detail.contains("mismatched asset"), "{assets:?}");
}

#[test]
fn a_receipt_bound_to_another_commit_is_a_conflict() {
    let report = reconcile_pair(
        "journal-complete.json",
        "observation-foreign-receipt.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.decision, Decision::Stop);
    assert!(!report.completion);
    let receipt = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::Receipt)
        .unwrap();
    assert_eq!(receipt.verdict, Verdict::Conflict);
}

#[test]
fn a_dry_run_never_claims_completion() {
    let report = reconcile_pair(
        "journal-dry-run.json",
        "observation-complete.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.mode, "dry-run");
    assert!(!report.completion);
    assert_ne!(report.decision, Decision::Complete);
    assert!(!report.retry_allowed);
}

#[test]
fn a_missing_journal_reads_as_unknown_and_is_never_retried() {
    let report = reconcile_files(
        &fixtures().join("journal-that-does-not-exist.json"),
        &fixtures().join("observation-complete.json"),
        DEFAULT_MAX_ATTEMPTS,
    )
    .unwrap();
    assert_eq!(report.decision, Decision::Stop);
    assert!(!report.completion);
    assert!(!report.retry_allowed);
    assert_eq!(report.first_unverified, Some(StageId::Preflight));
    assert!(
        report
            .stages
            .iter()
            .all(|outcome| outcome.verdict == Verdict::Unknown)
    );
    assert_eq!(report.stages.len(), StageId::ALL.len());
}

#[test]
fn a_malformed_journal_is_refused_rather_than_trusted() {
    let work = tempfile::tempdir().unwrap();
    let path = work.path().join("journal.json");
    std::fs::write(&path, "{\"schema_version\":1}").unwrap();
    let error = reconcile_files(
        &path,
        &fixtures().join("observation-complete.json"),
        DEFAULT_MAX_ATTEMPTS,
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("not a valid release journal"),
        "{error:#}"
    );
}

#[test]
fn the_attempt_bound_turns_a_delayed_retry_into_a_forward_fix() {
    let report = reconcile_pair(
        "journal-partial-exhausted.json",
        "observation-delayed.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    assert_eq!(report.attempts_used, 3);
    assert_eq!(report.decision, Decision::ForwardFix);
    assert!(!report.retry_allowed);
    assert!(!report.completion);
}

#[test]
fn an_observation_for_another_tag_is_not_evidence() {
    let mut observed = Observation::load(&fixtures().join("observation-complete.json")).unwrap();
    observed.tag = "v1.2.4".to_owned();
    let journal = Journal::load(&fixtures().join("journal-complete.json")).unwrap();
    let report = reconcile(Some(&journal), &observed, DEFAULT_MAX_ATTEMPTS).unwrap();
    assert_eq!(report.decision, Decision::Stop);
    assert!(
        report.notes.iter().any(|note| note.contains("another tag")),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_mutable_release_is_not_proof() {
    let mut observed = Observation::load(&fixtures().join("observation-complete.json")).unwrap();
    observed.release.as_mut().unwrap().immutable = false;
    let journal = Journal::load(&fixtures().join("journal-complete.json")).unwrap();
    let report = reconcile(Some(&journal), &observed, DEFAULT_MAX_ATTEMPTS).unwrap();
    assert_eq!(report.decision, Decision::Stop);
    let assets = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::ReleaseAssets)
        .unwrap();
    assert_eq!(assets.verdict, Verdict::Unknown);
    assert!(assets.detail.contains("mutable"), "{assets:?}");
}

#[test]
fn a_journal_stage_without_remote_evidence_is_unknown() {
    let mut journal = Journal::load(&fixtures().join("journal-complete.json")).unwrap();
    journal
        .stages
        .retain(|recorded| recorded.stage != StageId::CratePublication);
    let observed = Observation::load(&fixtures().join("observation-complete.json")).unwrap();
    let report = reconcile(Some(&journal), &observed, DEFAULT_MAX_ATTEMPTS).unwrap();
    let crate_stage = report
        .stages
        .iter()
        .find(|outcome| outcome.stage == StageId::CratePublication)
        .unwrap();
    assert_eq!(crate_stage.verdict, Verdict::Unknown);
    assert!(crate_stage.detail.contains("no record"), "{crate_stage:?}");
    assert_eq!(report.first_unverified, Some(StageId::CratePublication));
}

#[test]
fn the_report_renders_both_formats() {
    let report = reconcile_pair(
        "journal-partial.json",
        "observation-delayed.json",
        DEFAULT_MAX_ATTEMPTS,
    );
    let text = report.render(crate::report::Format::Text);
    assert!(
        text.contains("first_unverified=crate-publication"),
        "{text}"
    );
    assert!(text.contains("decision=retry"), "{text}");
    assert!(text.contains("authorizes_publication=false"), "{text}");
    let json = report.render(crate::report::Format::Json);
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["decision"], "retry");
    assert_eq!(parsed["authorizes_publication"], false);
    assert_eq!(parsed["first_unverified"], "crate-publication");
}

#[test]
fn an_observation_with_a_broken_commit_is_refused() {
    let work = tempfile::tempdir().unwrap();
    let path = work.path().join("observation.json");
    std::fs::write(
        &path,
        "{\"repository\":\"acme/widget\",\"tag\":\"v1.2.3\",\"tag_target_sha\":\"nope\"}",
    )
    .unwrap();
    let error = Observation::load(&path).unwrap_err();
    assert!(
        format!("{error:#}").contains("40-character hexadecimal"),
        "{error:#}"
    );
}

#[test]
fn the_default_mode_of_a_clean_journal_is_read_from_the_scope() {
    let journal = Journal::load(&fixtures().join("journal-complete.json")).unwrap();
    assert_eq!(journal.scope.mode, Mode::Tagged);
    assert_eq!(journal.first_unverified(), None);
}
