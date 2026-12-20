//! End-to-end coverage for the managed `pre-merge-commit` hook.
//!
//! `git-merge(1)` never invokes `pre-commit` — githooks(5) documents
//! `pre-merge-commit` as the hook "invoked ... after the merge has been carried
//! out successfully and before obtaining the proposed commit log message", and
//! that it "can be bypassed with the --no-verify option" — so a local
//! `git merge` (including `git pull`'s merge) on a protected branch would
//! create the merge commit with no guard at all. This fixture proves the
//! installed hook refuses that merge, and that the same merge proceeds on a
//! task branch.

#![allow(clippy::unwrap_used, clippy::expect_used)]
mod support;

// The shared hook e2e helpers: this fixture uses a subset of them.
#[allow(dead_code)]
#[path = "hook_e2e/helpers.rs"]
mod helpers;

use helpers::*;

/// A merge into a protected branch is refused by the branch guard, and the
/// same merge into a task branch succeeds: the guard blocks the mistake, not
/// merging itself.
///
/// The setup commits are made before `hook install`, because the installed
/// `pre-commit` hook would (correctly) refuse the setup commits on `main`.
#[test]
fn installed_pre_merge_commit_hook_refuses_a_merge_on_a_protected_branch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    run(harness().arg("--root").arg(root).arg("init"));

    git_ok(root, &["init", "-q"]);
    git_ok(root, &["config", "core.hooksPath", ".git/hooks"]);
    git_ok(root, &["config", "user.email", "e2e@example.test"]);
    git_ok(root, &["config", "user.name", "e2e"]);
    // Pin the branch name: the guard proves a name, and the runner's
    // `init.defaultBranch` decides it otherwise.
    git_ok(root, &["symbolic-ref", "HEAD", "refs/heads/main"]);

    std::fs::write(root.join("base.txt"), "base\n").expect("write base");
    git_ok(root, &["add", "-A"]);
    git_ok(root, &["commit", "-q", "-m", "chore: base"]);
    git_ok(root, &["switch", "-c", "feat/merge-source"]);
    std::fs::write(root.join("feature.txt"), "feature\n").expect("write feature");
    git_ok(root, &["add", "-A"]);
    git_ok(root, &["commit", "-q", "-m", "feat: source branch"]);
    git_ok(root, &["switch", "-c", "feat/merge-target"]);
    git_ok(root, &["switch", "main"]);
    std::fs::write(root.join("main-side.txt"), "main\n").expect("write main side");
    git_ok(root, &["add", "-A"]);
    git_ok(root, &["commit", "-q", "-m", "chore: main side"]);

    run(harness()
        .current_dir(root)
        .arg("--root")
        .arg(root)
        .arg("hook")
        .arg("install"));
    let bin = env!("CARGO_BIN_EXE_do-harness");

    // A merge into a task branch is a normal merge: the guard passes and the
    // fast gate (fmt, loc) runs over the merged tree.
    git_ok(root, &["switch", "feat/merge-target"]);
    let allowed = git_with_bin(root, bin)
        .args(["merge", "--no-ff", "feat/merge-source"])
        .output()
        .expect("spawn git merge on task branch");
    assert!(
        allowed.status.success(),
        "merge into a task branch must proceed: {}",
        String::from_utf8_lossy(&allowed.stderr)
    );

    // The same merge into protected `main` is refused before the merge commit
    // exists, naming the branch and the fix.
    git_ok(root, &["switch", "main"]);
    let refused = git_with_bin(root, bin)
        .args(["merge", "--no-ff", "feat/merge-source"])
        .output()
        .expect("spawn git merge on protected branch");
    assert!(
        !refused.status.success(),
        "merge into protected main must be refused by the pre-merge-commit hook"
    );
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("refusing to commit on protected branch 'main'"),
        "refusal must name the branch and the fix, got: {stderr}"
    );
    // The merge commit must not exist: HEAD stays the pre-merge commit.
    let subject = String::from_utf8_lossy(&git(root, &["log", "-1", "--pretty=format:%s"]).stdout)
        .to_string();
    assert_eq!(
        subject, "chore: main side",
        "protected main must not advance past its pre-merge commit"
    );
}
