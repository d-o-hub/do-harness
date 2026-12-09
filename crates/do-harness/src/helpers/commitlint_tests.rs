//! Unit tests for the commitlint helper's history window.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

fn git(root: &Path, args: &[&str]) {
    let status = crate::changes::git_command(root)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .expect("spawn git");
    assert!(status.success(), "git {args:?} failed");
}

fn commit(root: &Path, subject: &str) {
    git(root, &["commit", "-q", "--allow-empty", "-m", subject]);
}

/// A branch cut from a base whose own tip violates the invariant has nothing of
/// its own to lint, so the window passes: linting the base tip instead made the
/// gate unmeetable, because the PR title only becomes a commit at the squash
/// merge and every branch from that tip then failed before its first commit.
#[test]
fn a_branch_at_its_base_tip_lints_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    commit(root, "Feat: a legacy subject with capitals");

    lint_window(root, 1, false, None).expect("the base tip is not this branch's subject");
}

/// An explicit `--count N` still means "the last N commits", base tip
/// included: `commitlint_lints_from_a_linked_worktree` asks for exactly that.
#[test]
fn an_explicit_count_lints_the_named_window() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    commit(root, "Bad subject in history");

    assert!(
        lint_window(root, 2, true, None).is_err(),
        "--count must lint the requested window, not skip it"
    );
}

/// The same window still rejects a bad subject the branch adds on top.
#[test]
fn a_subject_on_top_of_the_base_is_linted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    commit(root, "chore: seed the base");
    git(root, &["checkout", "-q", "-b", "topic"]);
    commit(root, "Bad subject with no type");

    assert!(
        lint_window(root, 1, false, None).is_err(),
        "the added subject must be rejected"
    );
}
