//! Both-directions proofs for the release journal contract (#881).
//!
//! Every bound and every refusal is exercised against a real journal, and the
//! fixtures the recovery tests read are validated here, so a fixture that drifts
//! from the contract fails in one place instead of in a downstream comparison.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::fields::is_timestamp;
use super::*;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const DIGEST: &str = "sha256:1111111111111111111111111111111111111111111111111111111111111111";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/release-journal")
}

fn scope() -> Scope {
    Scope {
        repository: "acme/widget".to_owned(),
        tag: "v1.2.3".to_owned(),
        release_sha: SHA.to_owned(),
        workflow_run: Some(42),
        attempt: 1,
        mode: Mode::Tagged,
    }
}

fn verified(stage: StageId) -> StageRecord {
    StageRecord {
        stage,
        status: StageStatus::Verified,
        started_at: Some("2026-01-05T10:00:00Z".to_owned()),
        finished_at: Some("2026-01-05T10:04:00Z".to_owned()),
        expected: BTreeMap::new(),
        digests: BTreeMap::new(),
        evidence: BTreeMap::from([("signal_set".to_owned(), "release".to_owned())]),
        reason: None,
    }
}

#[test]
fn every_fixture_satisfies_the_contract() {
    let mut checked = 0;
    for entry in std::fs::read_dir(fixtures()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("journal-") || name.contains("unsupported-schema") {
            continue;
        }
        let journal = Journal::load(&path).unwrap_or_else(|error| {
            panic!("{} must load: {error:#}", path.display());
        });
        // The unsupported-schema fixture is the one journal that must fail; it
        // is written with version 9 and is asserted separately below.
        assert_eq!(journal.schema_version, JOURNAL_SCHEMA_VERSION);
        checked += 1;
    }
    assert!(checked >= 5, "the fixtures must cover several journals");
}

#[test]
fn unsupported_schema_is_refused() {
    let error = Journal::load(&fixtures().join("journal-unsupported-schema.json")).unwrap_err();
    assert!(
        format!("{error:#}").contains("schema version 9"),
        "{error:#}"
    );
}

#[test]
fn a_recorded_journal_round_trips_through_a_file() {
    let work = tempfile::tempdir().unwrap();
    let path = work.path().join("journal.json");
    let mut journal = Journal::new(scope()).unwrap();
    journal.record(verified(StageId::Preflight)).unwrap();
    journal.record(verified(StageId::Build)).unwrap();
    journal.save(&path).unwrap();

    let loaded = Journal::load(&path).unwrap();
    assert_eq!(loaded, journal);
    assert_eq!(loaded.first_unverified(), Some(StageId::TagVerification));
    assert!(loaded.summary().contains("release_sha=0123456789abcdef"));
}

#[test]
fn a_record_replaces_the_same_stage_and_keeps_publication_order() {
    let mut journal = Journal::new(scope()).unwrap();
    journal.record(verified(StageId::Build)).unwrap();
    journal.record(verified(StageId::Preflight)).unwrap();
    assert_eq!(
        journal
            .stages
            .iter()
            .map(|recorded| recorded.stage)
            .collect::<Vec<_>>(),
        vec![StageId::Preflight, StageId::Build]
    );
    let mut replaceable = Journal::new(scope()).unwrap();
    let mut pending = verified(StageId::Build);
    pending.status = StageStatus::Pending;
    pending.evidence.clear();
    replaceable.record(pending).unwrap();
    let mut failed = verified(StageId::Build);
    failed.status = StageStatus::Failed;
    failed.reason = Some("the build job concluded failure".to_owned());
    replaceable.record(failed).unwrap();
    assert_eq!(
        replaceable.stage(StageId::Build).unwrap().status,
        StageStatus::Failed
    );
}

#[test]
fn a_verified_stage_is_never_downgraded() {
    let mut journal = Journal::new(scope()).unwrap();
    journal.record(verified(StageId::Build)).unwrap();
    let mut pending = verified(StageId::Build);
    pending.status = StageStatus::Pending;
    pending.evidence.clear();
    let error = journal.record(pending).unwrap_err();
    assert!(
        format!("{error:#}").contains("never downgraded"),
        "{error:#}"
    );
}

#[test]
fn a_verified_stage_without_evidence_is_refused() {
    let mut journal = Journal::new(scope()).unwrap();
    let mut bare = verified(StageId::Build);
    bare.evidence.clear();
    let error = journal.record(bare).unwrap_err();
    assert!(
        format!("{error:#}").contains("verified without evidence"),
        "{error:#}"
    );
}

#[test]
fn a_failed_or_skipped_stage_needs_a_reason() {
    let mut journal = Journal::new(scope()).unwrap();
    let mut failed = verified(StageId::Build);
    failed.status = StageStatus::Failed;
    let error = journal.record(failed.clone()).unwrap_err();
    assert!(
        format!("{error:#}").contains("without a reason"),
        "{error:#}"
    );
    failed.reason = Some("the runner lost the toolchain".to_owned());
    journal.record(failed).unwrap();
}

#[test]
fn a_verified_stage_cannot_follow_an_unproved_one() {
    let mut journal = Journal::new(scope()).unwrap();
    let mut failed = verified(StageId::Build);
    failed.status = StageStatus::Failed;
    failed.reason = Some("the build job concluded failure".to_owned());
    journal.record(failed).unwrap();
    journal
        .record(verified(StageId::ReleaseAssets))
        .unwrap_err();
}

#[test]
fn a_stage_is_recorded_once_in_publication_order() {
    let mut journal = Journal::new(scope()).unwrap();
    journal.record(verified(StageId::Build)).unwrap();
    journal.record(verified(StageId::Preflight)).unwrap();
    let mut duplicated = journal.clone();
    duplicated.stages.push(verified(StageId::Build));
    let error = duplicated.validate().unwrap_err();
    assert!(
        format!("{error:#}").contains("in publication order"),
        "{error:#}"
    );
}

#[test]
fn the_scope_names_one_release_attempt() {
    for (mutate, expected) in [
        (
            (|scope: &mut Scope| scope.repository = "acme".to_owned()) as fn(&mut Scope),
            "owner/repo",
        ),
        (
            (|scope: &mut Scope| scope.tag = "1.2.3".to_owned()) as fn(&mut Scope),
            "release tag",
        ),
        (
            (|scope: &mut Scope| scope.release_sha = "0123".to_owned()) as fn(&mut Scope),
            "release commit",
        ),
        (
            (|scope: &mut Scope| scope.attempt = 0) as fn(&mut Scope),
            "outside 1..=",
        ),
        (
            (|scope: &mut Scope| scope.workflow_run = Some(0)) as fn(&mut Scope),
            "greater than zero",
        ),
    ] {
        let mut candidate = scope();
        mutate(&mut candidate);
        let error = Journal::new(candidate).unwrap_err();
        assert!(
            format!("{error:#}").contains(expected),
            "expected `{expected}` in {error:#}"
        );
    }
}

#[test]
fn the_bounds_are_enforced() {
    let mut journal = Journal::new(scope()).unwrap();
    let mut crowded = verified(StageId::Build);
    for index in 0..=MAX_FIELDS {
        crowded
            .evidence
            .insert(format!("key{index}"), "value".to_owned());
    }
    let error = journal.record(crowded).unwrap_err();
    assert!(
        format!("{error:#}").contains("at most 12 are kept"),
        "{error:#}"
    );

    let mut long = verified(StageId::Build);
    long.evidence
        .insert("detail".to_owned(), "x".repeat(MAX_TEXT + 1));
    let error = journal.record(long).unwrap_err();
    assert!(
        format!("{error:#}").contains("longer than 200 characters"),
        "{error:#}"
    );

    let mut bad_digest = verified(StageId::Build);
    bad_digest
        .digests
        .insert("artifact".to_owned(), "not-a-digest".to_owned());
    let error = journal.record(bad_digest).unwrap_err();
    assert!(format!("{error:#}").contains("SHA-256 digest"), "{error:#}");

    let mut bad_key = verified(StageId::Build);
    bad_key
        .evidence
        .insert("NotALowercaseKey".to_owned(), "value".to_owned());
    let error = journal.record(bad_key).unwrap_err();
    assert!(format!("{error:#}").contains("lowercase word"), "{error:#}");
}

#[test]
fn timestamps_are_rfc_3339_and_ordered() {
    let mut journal = Journal::new(scope()).unwrap();
    let mut backwards = verified(StageId::Build);
    backwards.started_at = Some("2026-01-05T10:04:00Z".to_owned());
    backwards.finished_at = Some("2026-01-05T10:00:00Z".to_owned());
    let error = journal.record(backwards).unwrap_err();
    assert!(
        format!("{error:#}").contains("before it started"),
        "{error:#}"
    );

    let mut malformed = verified(StageId::Build);
    malformed.started_at = Some("2026-01-05 10:00".to_owned());
    let error = journal.record(malformed).unwrap_err();
    assert!(format!("{error:#}").contains("RFC 3339"), "{error:#}");
}

#[test]
fn a_secret_never_survives_a_reason() {
    let redacted = redact("the push failed with ghp_abcdefghijklmnopqrstuvwxyz0123456789");
    assert!(!redacted.contains("ghp_"), "{redacted}");
    assert!(redacted.contains(REDACTED), "{redacted}");

    let sha_reason = format!("the tag points at {SHA} and the run failed");
    assert_eq!(redact(&sha_reason), sha_reason);
    assert!(!contains_secret(&sha_reason));

    let mut journal = Journal::new(scope()).unwrap();
    let mut leaky = verified(StageId::Build);
    leaky
        .evidence
        .insert("header".to_owned(), "Bearer abcdef".to_owned());
    let error = journal.record(leaky).unwrap_err();
    assert!(
        format!("{error:#}").contains("secret-like value"),
        "{error:#}"
    );
}

#[test]
fn a_field_entry_needs_a_key_and_a_value() {
    for (input, expected) in [
        (vec!["novalue".to_owned()], "KEY=VALUE"),
        (vec!["=value".to_owned()], "lowercase"),
        (vec!["key=".to_owned()], "empty"),
        (
            vec!["key=one".to_owned(), "key=two".to_owned()],
            "given twice",
        ),
    ] {
        let error = parse_fields(&input, "evidence").unwrap_err();
        assert!(
            format!("{error:#}").contains(expected),
            "expected `{expected}` in {error:#}"
        );
    }
    let parsed = parse_fields(&["key=value".to_owned()], "evidence").unwrap();
    assert_eq!(parsed.get("key").map(String::as_str), Some("value"));
}

#[test]
fn an_oversized_file_is_refused_before_parsing() {
    let work = tempfile::tempdir().unwrap();
    let path = work.path().join("huge.json");
    std::fs::write(&path, "x".repeat(MAX_JOURNAL_BYTES + 1)).unwrap();
    let error = Journal::load(&path).unwrap_err();
    assert!(format!("{error:#}").contains("caps one at"), "{error:#}");
}

#[test]
fn an_unknown_field_is_refused() {
    let work = tempfile::tempdir().unwrap();
    let path = work.path().join("unknown.json");
    std::fs::write(
        &path,
        format!(
            "{{\"schema_version\":1,\"scope\":{{\"repository\":\"acme/widget\",\"tag\":\"v1.2.3\",\
             \"release_sha\":\"{SHA}\",\"attempt\":1,\"mode\":\"tagged\",\"extra\":true}},\
             \"stages\":[]}}"
        ),
    )
    .unwrap();
    let error = Journal::load(&path).unwrap_err();
    assert!(
        format!("{error:#}").contains("valid release journal"),
        "{error:#}"
    );
}

#[test]
fn the_timestamp_format_matches_known_instants() {
    assert_eq!(timestamp_of(0), "1970-01-01T00:00:00Z");
    assert_eq!(timestamp_of(1_767_610_200), "2026-01-05T10:50:00Z");
    assert!(is_timestamp(&now()));
}

#[test]
fn a_digest_accepts_both_spellings() {
    assert!(is_digest(DIGEST));
    assert!(is_digest(&"a".repeat(64)));
    assert!(!is_digest(&"a".repeat(63)));
    assert!(!is_digest("sha256:zz"));
}
