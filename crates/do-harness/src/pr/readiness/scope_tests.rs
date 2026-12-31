//! Write-boundary re-resolution of the effective eligibility rule (#880).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use super::*;

fn config(root: &Path, body: &str) {
    std::fs::write(root.join("do-harness.toml"), body).unwrap();
}

#[test]
fn a_missing_declaration_selects_the_compiled_in_default() {
    let dir = tempfile::tempdir().unwrap();
    let scope = EvidenceScope::merge(dir.path()).unwrap();
    assert_eq!(scope.author_policy, AuthorPolicy::Owned);
    assert_eq!(scope.author_policy_source, PolicySource::Default);
    assert_eq!(scope.operation, MERGE_OPERATION);
    assert_eq!(scope.describe(), "owned (default)");
}

#[test]
fn a_repository_declaration_is_the_rule_and_the_source() {
    let dir = tempfile::tempdir().unwrap();
    config(
        dir.path(),
        "[pr]\nauthor_policy = \"owned-or-external-green\"\n",
    );
    let scope = EvidenceScope::merge(dir.path()).unwrap();
    assert_eq!(scope.author_policy, AuthorPolicy::OwnedOrExternalGreen);
    assert_eq!(scope.author_policy_source, PolicySource::Repository);
}

#[test]
fn a_tightening_declaration_is_visible_to_the_write_boundary() {
    let dir = tempfile::tempdir().unwrap();
    config(
        dir.path(),
        "[pr]\nauthor_policy = \"owned-or-external-green\"\n",
    );
    let sealed = EvidenceScope::merge(dir.path()).unwrap();

    config(dir.path(), "[pr]\nauthor_policy = \"owned\"\n");
    let now = sealed.recheck(dir.path(), None).unwrap();

    assert_ne!(sealed, now, "a tighter rule must not look unchanged");
    assert_eq!(now.author_policy, AuthorPolicy::Owned);
}

#[test]
fn a_comment_that_leaves_the_rule_alone_rechecks_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\nauthor_policy = \"owned\"\n");
    let sealed = EvidenceScope::merge(dir.path()).unwrap();

    config(
        dir.path(),
        "# the merge eligibility rule\n[pr]\nauthor_policy = \"owned\"\n",
    );
    assert_eq!(sealed.recheck(dir.path(), None).unwrap(), sealed);
}

#[test]
fn removing_a_declaration_moves_the_authority_back_to_the_default() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\nauthor_policy = \"owned\"\n");
    let sealed = EvidenceScope::merge(dir.path()).unwrap();

    config(dir.path(), "[hooks]\n");
    let now = sealed.recheck(dir.path(), None).unwrap();

    assert_ne!(sealed, now);
    assert_eq!(now.author_policy_source, PolicySource::Default);
}

#[test]
fn an_explicit_flag_survives_the_recheck_without_reading_the_file() {
    let dir = tempfile::tempdir().unwrap();
    // A broken declaration cannot block a deliberately narrow invocation
    // (#519), so the flag is re-applied rather than re-resolved.
    config(dir.path(), "[pr]\nauthor_policy = 7\n");
    let sealed = EvidenceScope::from_resolved(
        MERGE_OPERATION,
        Resolved {
            policy: AuthorPolicy::Owned,
            source: PolicySource::Flag,
        },
    );
    assert_eq!(sealed.recheck(dir.path(), None).unwrap(), sealed);
}

#[test]
fn a_declaration_that_cannot_be_read_fails_the_recheck_closed() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = EvidenceScope::merge(dir.path()).unwrap();
    std::fs::write(dir.path().join("do-harness.toml"), [0xff, 0xfe, 0x00]).unwrap();

    assert!(
        sealed.recheck(dir.path(), None).is_err(),
        "an unreadable declaration must stop the write, not select a default"
    );
}

#[test]
fn a_rejected_token_fails_the_recheck_closed() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = EvidenceScope::merge(dir.path()).unwrap();
    config(dir.path(), "[pr]\nauthor_policy = \"bogus\"\n");

    assert!(sealed.recheck(dir.path(), None).is_err());
}
