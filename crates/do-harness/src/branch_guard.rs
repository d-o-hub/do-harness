//! Refuses a commit made directly on a protected branch.
//!
//! Git's own protections are *receiving-side*: `receive.denyCurrentBranch`
//! "will deny a ref update to the currently checked out branch of a non-bare
//! repository" (`git-config(1)`, git 2.53.0), which is `git-receive-pack`
//! refusing in the repository being pushed to. `GitHub`'s branch protection is
//! likewise a push-side rule: it defines "whether collaborators can delete or
//! force push to the branch and set requirements for any pushes to the branch"
//! (*About protected branches*, `GitHub` Docs). Neither stops a commit from being
//! *created* on a local `main`, so the mistake surfaces later at push time with
//! a message about the remote rather than about the commit that caused it.
//!
//! The `pre-commit` hook is the documented place to catch it: githooks(5)
//! states that the hook "is invoked by git-commit(1) ... Exiting with a nonzero
//! status from this script causes the git commit command to abort before
//! creating a commit." The same entry records the honest limitation — the hook
//! "can be bypassed with the `--no-verify` option" — so this guard is a
//! guardrail, not a sandbox, and `AGENTS.md` bans `--no-verify` as the policy
//! half of that pair.
//!
//! The decision is pure and the branch probe is separate, following the
//! resolution/verification split the rest of the harness uses: a guard whose
//! rule cannot be tested in isolation gets re-litigated every time it fires.

use std::path::Path;

use anyhow::{Context, Result};

/// Reads the branch a commit would land on, or `None` for a detached `HEAD`.
///
/// Uses `git branch --show-current`, whose documented contract is exactly this
/// question: "Print the name of the current branch. In detached HEAD state,
/// nothing is printed" (git-branch(1), git 2.53.0). `git symbolic-ref` also
/// answers it, but only its *output* is documented; that it exits 1 for a
/// detached `HEAD` is an implementation detail, and a guard must not rest on
/// one.
///
/// # Errors
///
/// Fails closed when git cannot be run or exits non-zero: a guard that cannot
/// read the branch must not report the branch as safe.
pub fn current_branch(root: &Path) -> Result<Option<String>> {
    let output = crate::changes::git_command(root)
        .args(["branch", "--show-current"])
        .output()
        .context("reading the current branch")?;
    if !output.status.success() {
        anyhow::bail!(
            "git branch --show-current reported {} while reading the current branch",
            output.status
        );
    }
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok((!branch.is_empty()).then_some(branch))
}

/// The refusal message when `branch` is protected, or `None` when a commit may
/// proceed.
///
/// A detached `HEAD` is allowed: rebases, cherry-picks and CI checkouts commit
/// without a branch, so none of them can advance `main` by accident.
///
/// Names are matched case-insensitively. On a case-insensitive filesystem a
/// branch called `Main` may be the very ref `main` (`core.ignoreCase` exists
/// because git "work[s] better on filesystems that are not case sensitive, like
/// APFS, HFS+, FAT, NTFS" — git-config(1)), so an exact match would silently
/// protect nothing there. The cost is over-protection on case-sensitive
/// filesystems, where `Main` is a distinct ref: for a guard that blocks a
/// mistake, blocking one branch too many is the safe direction, and the refusal
/// names the branch that matched.
#[must_use]
pub fn refusal(branch: Option<&str>, protected: &[String]) -> Option<String> {
    let branch = branch?;
    if !protected
        .iter()
        .any(|entry| entry.eq_ignore_ascii_case(branch))
    {
        return None;
    }
    Some(format!(
        "refusing to commit on protected branch '{branch}'\n\n\
         {branch} is protected by the remote, not by git locally, so this commit\n\
         would succeed here and fail at push time instead. Commit on a task branch:\n\n\
         \x20   git switch -c <type>/<slug>\n\n\
         To change which branches are protected, set `[hooks] protected-branches`\n\
         in do-harness.toml; an explicit empty list disables the guard."
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn protected() -> Vec<String> {
        vec!["main".to_owned(), "master".to_owned()]
    }

    #[test]
    fn a_protected_branch_is_refused_with_the_fix_named() {
        let message = refusal(Some("main"), &protected()).expect("main is protected");
        assert!(message.contains("protected branch 'main'"), "{message}");
        assert!(
            message.contains("git switch -c"),
            "the refusal must name the fix, not just the rule: {message}"
        );
        assert!(
            message.contains("[hooks] protected-branches"),
            "the refusal must name the key that changes the rule: {message}"
        );
    }

    #[test]
    fn a_task_branch_is_allowed() {
        assert_eq!(
            refusal(Some("fix/docs-anchor-relative-bin"), &protected()),
            None
        );
        assert_eq!(refusal(Some("main-fix"), &protected()), None);
    }

    #[test]
    fn a_detached_head_is_allowed() {
        assert_eq!(refusal(None, &protected()), None);
    }

    #[test]
    fn an_empty_list_disables_the_guard() {
        assert_eq!(refusal(Some("main"), &[]), None);
    }

    #[test]
    fn a_case_variant_of_a_protected_name_is_protected_too() {
        // A case-insensitive filesystem can make `Main` the same ref as `main`
        // (git-config(1) documents `core.ignoreCase` for exactly those hosts),
        // so the guard over-protects rather than silently protecting nothing.
        let listed = vec!["main".to_owned()];
        assert!(refusal(Some("Main"), &listed).is_some());
        assert!(refusal(Some("MAIN"), &listed).is_some());
    }

    #[test]
    fn a_name_that_merely_contains_a_protected_one_is_allowed() {
        let listed = vec!["main".to_owned()];
        assert!(refusal(Some("main-fix"), &listed).is_none());
        assert!(refusal(Some("not-main"), &listed).is_none());
    }
}
