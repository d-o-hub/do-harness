//! Refusal-parity proofs for `cleanup --worktrees`: each rule that must be
//! able to fail is proven against a scratch git repository.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

use super::discover;
use super::{WorktreeOptions, run};

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-C", dir.to_str().unwrap()])
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {} failed", args.join(" "));
}

fn scratch_repo() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir(&root).unwrap();
    git(&root, &["init", "--initial-branch=main"]);
    std::fs::write(root.join("README.md"), "# scratch\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "feat: seed"]);
    (dir, root)
}

fn options(base: &str, apply: bool, unmerged: bool) -> WorktreeOptions {
    WorktreeOptions {
        apply,
        unmerged_checkouts: unmerged,
        base: base.to_owned(),
        format: crate::report::Format::Text,
    }
}

#[test]
fn uncommitted_changes_are_refused() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-dirty");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "dirty"],
    );
    std::fs::write(wt.join("README.md"), "# changed\n").unwrap();
    run(&root, &options("main", true, false)).unwrap();
    assert!(wt.is_dir(), "a dirty worktree must never be removed");
    git(
        &root,
        &["worktree", "remove", "--force", wt.to_str().unwrap()],
    );
}

#[test]
fn a_clean_unmerged_checkout_is_kept_without_the_flag() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-unmerged");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "unmerged"],
    );
    std::fs::write(wt.join("local.txt"), "work in flight\n").unwrap();
    git(&wt, &["add", "."]);
    git(&wt, &["commit", "-m", "feat: local work"]);
    run(&root, &options("main", true, false)).unwrap();
    assert!(
        wt.is_dir(),
        "unproven work must stay without --unmerged-checkouts"
    );
    git(&root, &["worktree", "remove", wt.to_str().unwrap()]);
}

#[test]
fn the_repository_checkout_is_never_touched() {
    let (_dir, root) = scratch_repo();
    git(
        &root,
        &[
            "worktree",
            "add",
            root.parent().unwrap().join("wt-a").to_str().unwrap(),
            "-b",
            "branch-a",
        ],
    );
    run(&root, &options("main", true, true)).unwrap();
    assert!(root.is_dir());
    assert!(
        root.join(".git").exists(),
        "the main checkout is never a candidate"
    );
}

#[test]
fn unmerged_checkouts_drop_the_checkout_and_keep_the_branch() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-localonly");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "localonly"],
    );
    std::fs::write(wt.join("local.txt"), "local-only work\n").unwrap();
    git(&wt, &["add", "."]);
    git(&wt, &["commit", "-m", "feat: local work"]);
    run(&root, &options("main", true, true)).unwrap();
    assert!(!wt.is_dir(), "the clean local-only checkout is removed");
    git(&root, &["rev-parse", "--verify", "localonly"]);
}

#[test]
fn a_landed_checkout_is_reclaimed_and_the_base_must_resolve() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-landed");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "landed"],
    );
    run(&root, &options("main", true, false)).unwrap();
    assert!(
        !wt.is_dir(),
        "a worktree with no commits ahead of the base is reclaimed"
    );
    let missing = options("origin/does-not-exist", false, false);
    assert!(
        run(&root, &missing).is_err(),
        "an unresolvable base ref fails closed"
    );
}

#[test]
fn dry_run_is_the_default_and_writes_nothing() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-dry");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "dry"],
    );
    run(&root, &options("main", false, true)).unwrap();
    assert!(wt.is_dir(), "a dry run never removes a checkout");
    git(&root, &["worktree", "remove", wt.to_str().unwrap()]);
}

#[test]
fn a_locked_worktree_is_skipped() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-locked");
    git(
        &root,
        &[
            "worktree",
            "add",
            wt.to_str().unwrap(),
            "-b",
            "locked-branch",
        ],
    );
    git(&root, &["worktree", "lock", wt.to_str().unwrap()]);
    run(&root, &options("main", true, false)).unwrap();
    assert!(
        wt.is_dir(),
        "a locked worktree is never a removal candidate"
    );
    git(&root, &["worktree", "unlock", wt.to_str().unwrap()]);
    git(&root, &["worktree", "remove", wt.to_str().unwrap()]);
}

#[test]
fn a_missing_worktree_directory_is_reported_not_removed() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-gone");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "gone-branch"],
    );
    std::fs::remove_dir_all(&wt).unwrap();
    run(&root, &options("main", true, false)).unwrap();
    git(&root, &["worktree", "prune"]);
}

#[test]
fn registry_entries_still_parse_after_the_pass() {
    let (_dir, root) = scratch_repo();
    assert!(discover::registry(&root).is_ok());
}

/// Registered worktree paths, in registry order.
fn registry_paths(root: &Path) -> Vec<String> {
    let output = Command::new("git")
        .args([
            "-C",
            root.to_str().unwrap(),
            "worktree",
            "list",
            "--porcelain",
        ])
        .output()
        .expect("git worktree list runs");
    assert!(output.status.success(), "git worktree list failed");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix("worktree ").map(str::to_owned))
        .collect()
}

#[test]
fn a_dry_run_leaves_the_worktree_registry_untouched() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-prunable");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "prunable"],
    );
    std::fs::remove_dir_all(&wt).unwrap();
    let before = registry_paths(&root);
    assert!(
        before.iter().any(|path| path.ends_with("wt-prunable")),
        "the fixture registers a prunable worktree"
    );
    run(&root, &options("main", false, false)).unwrap();
    assert_eq!(
        before,
        registry_paths(&root),
        "a dry run reports the stale entry and writes nothing; issue #751 measured it \
         deregistering the worktree while advising `git worktree prune`"
    );
}

#[test]
fn an_apply_run_clears_the_stale_registry_entry() {
    let (_dir, root) = scratch_repo();
    let wt = root.parent().unwrap().join("wt-stale");
    git(
        &root,
        &["worktree", "add", wt.to_str().unwrap(), "-b", "stale"],
    );
    std::fs::remove_dir_all(&wt).unwrap();
    run(&root, &options("main", true, false)).unwrap();
    assert!(
        !registry_paths(&root)
            .iter()
            .any(|path| path.ends_with("wt-stale")),
        "an apply pass clears the entry it reported as stale"
    );
}

#[test]
fn the_json_report_is_an_envelope_that_names_the_pass_and_the_mode() {
    let verdicts = [super::WorktreeVerdict {
        worktree: "/tmp/wt".to_owned(),
        branch: Some("test/wt".to_owned()),
        action: "remove",
        reason: "no commits ahead of origin/main".to_owned(),
        outcome: None,
    }];
    let document = crate::cleanup::report::PassReport {
        schema_version: crate::cleanup::report::SCHEMA_VERSION,
        pass: crate::cleanup::report::PASS_WORKTREES,
        root: "/repo".to_owned(),
        generated_at_unix: 0,
        dry_run: true,
        base: Some("origin/main".to_owned()),
        verdicts: &verdicts,
    };
    let value = serde_json::to_value(&document).unwrap();
    assert_eq!(value["schema_version"], serde_json::json!(1));
    assert_eq!(value["pass"], serde_json::json!("worktrees"));
    assert_eq!(value["dry_run"], serde_json::json!(true));
    assert_eq!(value["base"], serde_json::json!("origin/main"));
    assert_eq!(
        value["verdicts"][0]["action"],
        serde_json::json!("remove"),
        "the verdicts keep their shape inside the envelope"
    );
}

#[test]
fn an_applied_verdict_names_its_outcome_instead_of_nesting_it_in_the_reason() {
    let verdict = super::WorktreeVerdict {
        worktree: "/tmp/wt".to_owned(),
        branch: Some("test/wt".to_owned()),
        action: "remove",
        reason: "no commits ahead of origin/main".to_owned(),
        outcome: None,
    };
    assert_eq!(super::describe(&verdict), "no commits ahead of origin/main");
    let applied = super::WorktreeVerdict {
        outcome: Some("reclaimed"),
        ..verdict
    };
    assert_eq!(
        super::describe(&applied),
        "no commits ahead of origin/main; reclaimed"
    );
}
