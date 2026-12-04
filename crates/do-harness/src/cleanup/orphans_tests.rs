//! Refusal-parity proofs for `cleanup --orphans`: every rule that must be able
//! to fail is proven against scratch git repositories, because the pass deletes
//! directories.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{OrphanOptions, judge, plan, run};
use crate::report::Format;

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

/// A repository whose `origin` is a real bare remote, with `main` published.
fn scratch_remote(name: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let remote = dir.path().join(format!("{name}-remote.git"));
    let root = dir.path().join(format!("{name}-repo"));
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--bare", "--initial-branch=main"]);
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "--initial-branch=main"]);
    std::fs::write(root.join("README.md"), "scratch\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "feat: seed"]);
    git(
        &root,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&root, &["push", "-u", "origin", "main"]);
    git(&root, &["fetch", "origin"]);
    (dir, root, remote)
}

/// A clone of `remote` placed beside the scratch repository: the shape of an
/// orphaned checkout (its refs live inside its own directory).
fn clone_beside(dir: &Path, remote: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    git(
        dir,
        &[
            "clone",
            "--quiet",
            remote.to_str().unwrap(),
            path.to_str().unwrap(),
        ],
    );
    path
}

fn options(apply: bool, unmerged: bool, rescue: Option<PathBuf>) -> OrphanOptions {
    OrphanOptions {
        apply,
        roots: Vec::new(),
        rescue,
        unmerged_checkouts: unmerged,
        format: Format::Json,
    }
}

#[test]
fn a_clean_clone_of_this_repository_is_reclaimed() {
    let (dir, root, remote) = scratch_remote("clean");
    let orphan = clone_beside(dir.path(), &remote, "orphan-clean");

    let verdict = judge(&orphan, &options(false, false, None));
    assert_eq!(verdict.action, "remove", "{}", verdict.reason);
    assert!(!verdict.unpushed);

    run(&root, &options(true, false, None)).unwrap();
    assert!(!orphan.exists(), "a proven clone must be reclaimed");
}

#[test]
fn a_dirty_clone_is_kept() {
    let (dir, root, remote) = scratch_remote("dirty");
    let orphan = clone_beside(dir.path(), &remote, "orphan-dirty");
    std::fs::write(orphan.join("README.md"), "changed\n").unwrap();

    let verdict = judge(&orphan, &options(false, false, None));
    assert_eq!(verdict.action, "keep");
    assert!(
        verdict.reason.contains("uncommitted change"),
        "{}",
        verdict.reason
    );

    run(&root, &options(true, false, None)).unwrap();
    assert!(orphan.is_dir(), "uncommitted work must never be removed");
}

#[test]
fn a_local_only_clone_needs_the_flag() {
    let (dir, root, remote) = scratch_remote("local");
    let orphan = clone_beside(dir.path(), &remote, "orphan-local");
    std::fs::write(orphan.join("work.txt"), "in flight\n").unwrap();
    git(&orphan, &["add", "."]);
    git(&orphan, &["commit", "-m", "feat: local work"]);

    let kept = judge(&orphan, &options(false, false, None));
    assert_eq!(kept.action, "keep");
    assert!(
        kept.unpushed,
        "a local-only head must be reported as unpushed"
    );

    let removable = judge(&orphan, &options(false, true, None));
    assert_eq!(removable.action, "remove", "{}", removable.reason);

    run(&root, &options(true, false, None)).unwrap();
    assert!(orphan.is_dir(), "without --unmerged-checkouts it must stay");
    run(&root, &options(true, true, None)).unwrap();
    assert!(!orphan.exists(), "with --unmerged-checkouts it may go");
}

#[test]
fn a_rescue_pack_bundles_unpushed_refs_before_removal() {
    let (dir, root, remote) = scratch_remote("rescue");
    let orphan = clone_beside(dir.path(), &remote, "orphan-rescue");
    std::fs::write(orphan.join("work.txt"), "in flight\n").unwrap();
    git(&orphan, &["add", "."]);
    git(&orphan, &["commit", "-m", "feat: local work"]);
    let pack = dir.path().join("rescue");

    run(&root, &options(true, true, Some(pack.clone()))).unwrap();
    assert!(!orphan.exists(), "the checkout is reclaimed");

    let bundle = pack.join("orphan-rescue").join("refs.bundle");
    assert!(bundle.is_file(), "unpushed refs must be bundled");
    let restored = dir.path().join("restored");
    std::fs::create_dir_all(&restored).unwrap();
    git(&restored, &["init", "--quiet"]);
    git(
        &restored,
        &[
            "fetch",
            "--quiet",
            bundle.to_str().unwrap(),
            "refs/heads/*:refs/heads/*",
        ],
    );
    assert!(
        restored.join("work.txt").exists()
            || git_stdout(&restored, &["log", "--all", "--oneline"]).contains("feat: local work"),
        "the bundle must carry the local-only commit"
    );
}

#[test]
fn a_foreign_repository_is_not_a_candidate() {
    let (dir, root, remote) = scratch_remote("ours");
    let foreign = clone_beside(dir.path(), &remote, "not-ours");
    git(
        &foreign,
        &["remote", "set-url", "origin", "/nonexistent/elsewhere.git"],
    );

    let verdicts = plan(&root, &options(false, false, None)).unwrap();
    assert!(
        verdicts
            .iter()
            .all(|verdict| !verdict.path.contains("not-ours")),
        "a checkout of another repository must never be reported"
    );
}

#[test]
fn registered_worktrees_and_the_main_checkout_are_never_orphans() {
    let (dir, root, _remote) = scratch_remote("registered");
    let worktree = dir.path().join("wt-feature");
    git(
        &root,
        &[
            "worktree",
            "add",
            "-b",
            "feature",
            worktree.to_str().unwrap(),
        ],
    );

    let verdicts = plan(&root, &options(false, false, None)).unwrap();
    let paths: Vec<&str> = verdicts
        .iter()
        .map(|verdict| verdict.path.as_str())
        .collect();
    assert!(
        paths.iter().all(|path| !path.contains("wt-feature")),
        "a registered worktree is not an orphan: {paths:?}"
    );
    assert!(
        paths.iter().all(|path| !path.ends_with("/registered-repo")),
        "the main checkout is never an orphan: {paths:?}"
    );
}

fn git_stdout(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-C", dir.to_str().unwrap()])
        .args(args)
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}
