//! Pure parsing and classification checks for the cleanup verdict engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::discover::parse;
use super::{ALL_REASONS, Reason};

#[test]
fn porcelain_blocks_carry_branch_lock_and_prune_state() {
    let entries = parse(
        "worktree /repo\nHEAD aaaa\nbranch refs/heads/main\n\n\
         worktree /repo/wt\nHEAD bbbb\nbranch refs/heads/topic\nlocked network share\n\n\
         worktree /repo/gone\nHEAD cccc\ndetached\nprunable gitdir file points to non-existent location\n",
    )
    .unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].branch.as_deref(), Some("main"));
    assert_eq!(entries[1].branch.as_deref(), Some("topic"));
    assert_eq!(entries[1].locked.as_deref(), Some("network share"));
    assert!(entries[2].detached);
    assert!(entries[2].prunable.is_some());
}

#[test]
fn a_block_without_a_head_is_rejected() {
    assert!(parse("worktree /repo\nbranch refs/heads/main\n").is_err());
}

#[test]
fn every_reason_round_trips_and_only_failures_are_errors() {
    for reason in ALL_REASONS {
        assert_eq!(Reason::from_code(reason.as_str()), Some(reason));
    }
    assert_eq!(Reason::from_code("not-a-reason"), None);
    for reason in [
        Reason::Dirty,
        Reason::Locked,
        Reason::Kept,
        Reason::Unmerged,
    ] {
        assert!(
            !reason.is_error_class(),
            "{} is a safety skip",
            reason.as_str()
        );
    }
    for reason in [Reason::Unproven, Reason::StaleBase, Reason::DeleteFailed] {
        assert!(reason.is_error_class(), "{} is an error", reason.as_str());
    }
}

#[test]
fn a_candidate_names_the_checkout_the_pass_removes() {
    let candidate = super::Candidate {
        worktree: "/wt".to_owned(),
        branch: Some("b".to_owned()),
        head: "abc".to_owned(),
        target_dir: Some("/wt/target".to_owned()),
        target_bytes: Some(2048),
        checkout_bytes: Some(1024),
        probe: None,
        merge_proof: super::proof::MergeProof::unproven(),
        verdict: super::Verdict::Cleaned,
        reason: None,
        reclaimed_bytes: Some(3072),
        duration_ms: 0,
    };
    let cleaned = super::report::checkout_note(&candidate);
    assert!(cleaned.contains("checkout removed"), "{cleaned}");
    assert!(cleaned.contains("1.0 KiB"), "{cleaned}");
    let eligible = super::Candidate {
        verdict: super::Verdict::Eligible,
        ..candidate
    };
    assert!(
        super::report::checkout_note(&eligible).contains("checkout would be removed"),
        "a dry run states what it would delete"
    );
}
