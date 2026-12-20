//! Unit tests for the hook script generator.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use std::path::Path;

/// Runs the native commitlint message mode against `content` — the same
/// code path the delegating wrapper reaches, without needing the built
/// binary on PATH (the wrapper parity is covered by `tests/native_helpers`).
fn lint_message(content: &str) -> bool {
    let msg = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(msg.path(), content).unwrap();
    match crate::helpers::commitlint::run(Path::new("."), Some(msg.path()), None, None) {
        Ok(()) => true,
        Err(crate::helpers::HelperError::Violation(_)) => false,
        Err(other) => panic!("unexpected helper error: {other}"),
    }
}

#[test]
fn commitlint_message_mode_accepts_single_word_subject() {
    assert!(lint_message("fix: typo\n"));
    assert!(lint_message("# comment\n# template line\nfix: typo\n"));
}

#[test]
fn commitlint_message_mode_rejects_bad_subjects() {
    assert!(!lint_message("Fix: Typo\n"));
    assert!(!lint_message("fix: Typo\n"));
    assert!(!lint_message("bare non-conventional\n"));
}

#[test]
fn script_body_contains_runtime_resolution_order() {
    let body = script_body(&only_args(&["fmt".to_owned()]), false);
    assert!(body.contains("DO_HARNESS_BIN"));
    assert!(body.contains("command -v do-harness"));
    assert!(body.contains("target/release/do-harness"));
    assert!(body.contains("verify --fail-fast --record --only fmt"));
}

/// Range selection is opt-in and fires only for an unambiguous pushed
/// range: git hands the hook `(local ref, local sha, remote ref, remote
/// sha)` on stdin, and the remote sha is the base of the range being
/// published. Everything else — a new ref (all-zero sha), two different
/// bases, a terminal on stdin — falls back to the full suite, because a
/// gate that guesses its own scope is worse than a slow one.
#[test]
fn range_body_passes_the_pushed_base_and_falls_back_to_the_full_suite() {
    let body = script_body("", true);
    assert!(
        body.contains(r#"verify --since "$BASE" --fail-fast --record"#),
        "range body must pass the derived base as --since: {body}"
    );
    assert!(
        body.contains("BASES=2") && body.contains(r"[ ! -t 0 ]"),
        "range body must refuse an ambiguous or missing range: {body}"
    );
    assert!(
        body.contains(r#"exec "$BIN" --root "$ROOT" verify --fail-fast --record"#),
        "the full-suite fallback must still be reachable: {body}"
    );
    assert!(
        body.contains("0000000000000000000000000000000000000000"),
        "a new ref carries an all-zero remote sha and must not select: {body}"
    );
    // The default body never selects by change: an adopter who did not opt
    // in must not silently get a narrower gate.
    // (`GIT_REPLACE_REF_BASE` in the prologue's unset list is why the
    // check names the assignment, not the bare word.)
    assert!(!script_body("", false).contains("--since"));
    assert!(!script_body("", false).contains("\nBASE="));
}

#[test]
fn script_body_resolves_windows_exe_suffix() {
    // Git Bash on Windows resolves `command -v do-harness` to the `.exe`,
    // but the explicit repo fallback must try the suffix too.
    let body = script_body("", false);
    assert!(body.contains(r#"BIN="$BIN.exe""#));
}

/// The staleness warning must sit outside the resolution branches, so a
/// stale binary found on `PATH` warns too. Previously the check lived only
/// in the repo-fallback branch, so a `cargo install`ed binary older than
/// the sources ran silently and the repo build was ignored.
#[test]
fn script_body_warns_about_a_stale_binary_from_any_source() {
    let body = script_body("", false);
    let warn = body
        .find("older than workspace sources")
        .expect("staleness warning missing");
    let path_branch = body
        .find("command -v do-harness")
        .expect("PATH branch missing");
    let exe_fallback = body
        .find(r#"BIN="$BIN.exe""#)
        .expect("exe fallback missing");
    // It is emitted after the resolution block, not nested inside one arm.
    assert!(
        warn > path_branch && warn > exe_fallback,
        "staleness check must follow the whole resolution block"
    );
    // The closing `fi` of the resolution block precedes the warning, so the
    // warning is not inside any branch.
    let resolution_end = body[..warn].rfind("\nfi\n").expect("resolution `fi`");
    assert!(
        resolution_end < warn,
        "warning must be outside the resolution if/elif/else"
    );
}

/// A repo build newer than the resolved binary must win, so a globally
/// installed stale CLI cannot run old policy in a dev checkout.
/// `DO_HARNESS_BIN` is an explicit choice and is never overridden.
#[test]
fn script_body_prefers_a_fresher_repo_build() {
    let body = script_body("", false);
    let prefer = body
        .find(r#""$REPO_BIN" -nt "$BIN""#)
        .expect("fresher-repo-build guard missing");
    // Examine the whole `if` statement, which begins before the tested
    // fragment; the DO_HARNESS_BIN condition is part of the same statement.
    let start = body[..prefer].rfind("\nif [").map_or(0, |n| n + 1);
    let end = body[prefer..]
        .find("\nfi")
        .map_or(body.len(), |n| prefer + n);
    let guard = &body[start..end];
    assert!(
        guard.contains("DO_HARNESS_BIN"),
        "explicit pin must not be overridden: {guard}"
    );
    // And it must sit after the resolution block, before the warning.
    let warn = body.find("older than workspace sources").unwrap();
    assert!(
        prefer < warn,
        "preference applies before the staleness warning"
    );
}

/// Git exports its repository view to every hook; in a linked worktree
/// that is an absolute `GIT_DIR` into the shared gitdir. Inheriting it
/// makes nested git calls and sandboxed tests resolve the hook's
/// repository (observed: `exit_classification`'s not-a-repository
/// precondition failing on a push made from a worktree), so the generated
/// verify hooks must clear the same set `changes::GIT_VIEW_ENV` clears
/// before resolving `ROOT`.
#[test]
fn script_body_clears_the_hook_inherited_git_view() {
    let body = script_body("", false);
    let unset = body.find("unset GIT_DIR").expect("git-view scrub missing");
    let root = body
        .find("ROOT=$(git rev-parse --show-toplevel)")
        .expect("ROOT resolution missing");
    assert!(unset < root, "scrub must precede ROOT resolution");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_IMPLICIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CEILING_DIRECTORIES",
        "GIT_DISCOVERY_ACROSS_FILESYSTEM",
        "GIT_NAMESPACE",
        "GIT_PREFIX",
        "GIT_COMMON_DIR",
        "GIT_SHALLOW_FILE",
        "GIT_GRAFT_FILE",
        "GIT_REPLACE_REF_BASE",
        "GIT_NO_REPLACE_OBJECTS",
        "GIT_INTERNAL_SUPER_PREFIX",
    ] {
        assert!(body.contains(key), "scrub must clear {key}");
    }
    // `GIT_CONFIG*` is deliberately inherited: it carries the caller's -c.
    // Check the unset statements themselves, not the rationale comment.
    for line in body
        .lines()
        .filter(|line| line.trim_start().starts_with("unset"))
    {
        assert!(
            !line.contains("GIT_CONFIG"),
            "config-carrying variables stay inherited: {line}"
        );
    }
}

#[test]
fn commit_msg_body_contains_resolution_and_message_arg() {
    let body = commit_msg_body();
    assert!(body.contains(MARKER));
    assert!(body.contains("DO_HARNESS_BIN"));
    assert!(body.contains("command -v do-harness"));
    assert!(body.contains("target/release/do-harness"));
    assert!(body.contains("helpers commitlint --message \"$1\""));
    assert!(!body.contains("verify --fail-fast"));
}

/// The commit-msg hook is a managed hook too, so it must clear the inherited
/// repository view like the verify hooks: the generated scripts all claim
/// that scrub (see `ENV_CLEAR`), and a linked worktree exports `GIT_DIR` to
/// this hook exactly as to the others.
#[test]
fn commit_msg_body_clears_the_hook_inherited_git_view() {
    let body = commit_msg_body();
    let unset = body.find("unset GIT_DIR").expect("git-view scrub missing");
    let root = body
        .find("ROOT=$(git rev-parse --show-toplevel")
        .expect("ROOT resolution missing");
    assert!(unset < root, "scrub must precede ROOT resolution");
}

/// The template set `hook diff` and `doctor` compare against must cover every
/// managed hook file in `MANAGED_HOOKS` order, so a drifted or missing file
/// cannot hide behind an outdated expected list.
#[test]
fn expected_hooks_covers_every_managed_hook_in_order() {
    let expected = expected_hooks(&[], &[], false);
    let names: Vec<_> = expected.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, MANAGED_HOOKS);

    // pre-merge-commit reuses the pre-commit body: git-merge(1) never
    // invokes pre-commit, so the guard and the fast gate travel with it.
    let bodies: std::collections::HashMap<_, _> = expected.into_iter().collect();
    assert_eq!(
        bodies.get("pre-merge-commit"),
        bodies.get("pre-commit"),
        "the merge hook must carry the commit gate (guard + verify)"
    );
    assert!(
        bodies
            .get("pre-merge-commit")
            .expect("merge body present")
            .contains("hook guard"),
        "the merge hook must carry the protected-branch guard"
    );
}

#[test]
fn pre_commit_body_guards_the_branch_before_running_sensors() {
    let body = pre_commit_body("");
    let guard = body
        .find("hook guard")
        .expect("the pre-commit body must carry the protected-branch guard");
    let verify = body
        .find("verify --fail-fast")
        .expect("the pre-commit body must still run the sensors");
    assert!(
        guard < verify,
        "the guard must run before verify, so a stray commit costs no sensor time"
    );
    assert!(body.contains(MARKER));
}

#[test]
fn pre_push_body_has_no_branch_guard() {
    // Pushing a fast-forwarded `main` is a legitimate maintainer action;
    // the guard is about creating commits on a protected branch.
    assert!(!script_body("", false).contains("hook guard"));
}

#[test]
fn commit_msg_body_never_silently_skips() {
    // Fail-closed: no `exit 0` escape hatch may remain in the hook body.
    // A broken guard must block the commit (exit 2), never skip the lint.
    assert!(!commit_msg_body().contains("exit 0"));
}

/// Writes the generated hook body plus a dummy message file into `dir`
/// and executes the hook there, returning the exit code (None = killed).
///
/// Hook-inherited repository variables are removed so the generated
/// hook's `git rev-parse` resolves the fixture directory, not the caller's
/// repository.
fn run_commit_msg_hook(dir: &Path) -> Option<i32> {
    let hook = dir.join("commit-msg");
    std::fs::write(&hook, commit_msg_body()).unwrap();
    let msg = dir.join("COMMIT_EDITMSG");
    std::fs::write(&msg, "fix: typo\n").unwrap();
    let mut command = crate::shell::bash();
    command.arg(&hook).arg(&msg).current_dir(dir);
    crate::changes::clear_git_view(&mut command);
    command.status().unwrap().code()
}

#[test]
fn commit_msg_hook_blocks_commit_outside_git_repo() {
    let temp = tempfile::tempdir().unwrap();
    assert_eq!(run_commit_msg_hook(temp.path()), Some(2));
}
/// A PATH that contains only the directories holding the tools the hook
/// needs (bash, git), so no `do-harness` binary is resolvable while the
/// hook can still run.
fn tool_only_path() -> std::ffi::OsString {
    let mut dirs = Vec::new();
    for tool in ["bash", "git"] {
        let path = std::env::var_os("PATH").unwrap();
        for candidate in std::env::split_paths(&path) {
            if candidate.join(tool).is_file() {
                dirs.push(candidate);
                break;
            }
        }
    }
    std::env::join_paths(dirs).unwrap()
}

#[test]
fn commit_msg_hook_blocks_commit_without_resolvable_binary() {
    // With no binary resolvable (neither DO_HARNESS_BIN, PATH, nor the
    // repo fallback), the hook must block the commit with exit 2 rather
    // than skip the lint.
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("commit-msg"), commit_msg_body()).unwrap();
    std::fs::write(temp.path().join("COMMIT_EDITMSG"), "fix: typo\n").unwrap();
    let status = crate::changes::git_command(temp.path())
        .args(["init", "-q"])
        .status()
        .unwrap();
    assert!(status.success());
    let mut command = crate::shell::bash();
    command
        .arg(temp.path().join("commit-msg"))
        .arg(temp.path().join("COMMIT_EDITMSG"))
        .current_dir(temp.path())
        .env("DO_HARNESS_BIN", temp.path().join("does-not-exist"))
        .env("PATH", tool_only_path());
    crate::changes::clear_git_view(&mut command);
    let code = command.status().unwrap().code();
    assert_eq!(code, Some(2));
}
