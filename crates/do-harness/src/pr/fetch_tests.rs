//! Unit table for the merge-impact prefetch (#520).
//!
//! The network is not involved: `plan`, `head_present` and `head_available` are
//! questions about which objects a local repository already has, and the
//! failure formatting is a pure function. The end-to-end fetch behaviour — a
//! real shallow clone becoming provable, the worktree staying untouched, an
//! unreachable remote yielding `UNKNOWN` — lives in `tests/pr_fetch.rs`,
//! because it needs a real remote.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::{
    DEEPEN_INCREMENT, FETCH_TIMEOUT, MAX_DEPTHEN_STEPS, PrefetchOutcome, REF_PREFIX, Step,
    format_diagnostic, head_available, head_present, parse_timeout, plan,
};

#[cfg(unix)]
use std::time::Instant;

#[cfg(unix)]
use super::{STDERR_CAP, drain_pipe_bounded, run_command_bounded};

/// Builds a repository with one commit and returns its SHA.
fn repo_with_commit(dir: &Path) -> String {
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .expect("spawn git");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "base"]);
    String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_owned()
}

/// Creates the tracked pull-request ref for `number` at `sha`.
fn track_head(dir: &Path, number: u64, sha: &str) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(["update-ref", &format!("{REF_PREFIX}/{number}"), sha])
        .status()
        .expect("spawn git");
    assert!(status.success());
}

/// A full clone fetches nothing, even though it has never heard of our ref
/// namespace.
///
/// This is the case that makes the prefetch free on the common path. The head is
/// judged by the *commit*, not by the ref: a normal clone that checked the
/// branch out has the commit and no `refs/remotes/pr-triage/*`, and fetching
/// anyway would cost network on every single `pr no-effect` run.
#[test]
fn a_full_clone_with_both_commits_plans_no_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let sha = repo_with_commit(dir.path());

    assert!(
        !head_present(dir.path(), 7),
        "the fixture must not pre-create the tracked ref"
    );
    assert!(
        head_available(dir.path(), 7, &sha),
        "the head commit itself is present"
    );
    assert_eq!(
        plan(dir.path(), 7, &sha, &sha),
        Vec::<Step>::new(),
        "nothing is missing, so nothing is fetched"
    );
}

/// Both sides missing plans exactly the two documented fetches, in order.
#[test]
fn a_missing_base_and_head_plan_the_two_documented_fetches() {
    let dir = tempfile::tempdir().unwrap();
    let sha = repo_with_commit(dir.path());
    let missing = "9".repeat(40);

    let steps = plan(dir.path(), 42, &missing, &missing);
    assert_eq!(steps.len(), 2, "{steps:#?}");

    // The base is fetched first: it is the smaller, more useful object.
    assert_eq!(
        steps[0].args,
        vec!["--no-tags".to_owned(), "origin".to_owned(), missing.clone()]
    );
    assert_eq!(
        steps[0].command(),
        format!("git fetch --no-tags origin {missing}")
    );

    // The head goes only into the pr-triage namespace, never a branch.
    assert_eq!(
        steps[1].args,
        vec![
            "--no-tags".to_owned(),
            "origin".to_owned(),
            format!("+refs/pull/42/head:{REF_PREFIX}/42")
        ]
    );
    assert!(
        steps[1].args[2].ends_with(&format!(":{REF_PREFIX}/42")),
        "the head must land under {}, never a branch: {}",
        REF_PREFIX,
        steps[1].args[2]
    );

    // The present commit is not re-fetched.
    assert!(
        plan(dir.path(), 42, &sha, &sha).is_empty(),
        "an already-present pair must not be fetched again"
    );
}

/// Each missing side is planned independently.
#[test]
fn only_the_missing_side_is_planned() {
    let dir = tempfile::tempdir().unwrap();
    let sha = repo_with_commit(dir.path());

    // Base present, head missing.
    let steps = plan(dir.path(), 3, &sha, &"6".repeat(40));
    assert_eq!(steps.len(), 1, "{steps:#?}");
    assert!(steps[0].args[2].contains("refs/pull/3/head"), "{steps:#?}");

    // Head present, base missing.
    let missing = "8".repeat(40);
    let steps = plan(dir.path(), 3, &missing, &sha);
    assert_eq!(steps.len(), 1, "{steps:#?}");
    assert_eq!(steps[0].args[2], missing, "{steps:#?}");
}

/// A tracked ref alone satisfies the head side: a shallow fetch of the pull ref
/// can carry the ref while the commit stays absent, and re-fetching it would
/// never converge.
#[test]
fn a_tracked_head_ref_counts_as_available() {
    let dir = tempfile::tempdir().unwrap();
    let sha = repo_with_commit(dir.path());
    track_head(dir.path(), 11, &sha);

    assert!(head_present(dir.path(), 11));
    assert!(
        head_available(dir.path(), 11, &"5".repeat(40)),
        "the ref resolves even though the reported commit does not"
    );
    // Only the base is left to fetch.
    let steps = plan(dir.path(), 11, &"5".repeat(40), &"5".repeat(40));
    assert_eq!(steps.len(), 1, "{steps:#?}");
    assert_eq!(steps[0].args[2], "5".repeat(40), "{steps:#?}");
}

/// An empty base OID plans no base fetch: an absent OID is not a commit to ask
/// for, and `git fetch origin ""` would be a confusing failure.
#[test]
fn an_empty_base_oid_is_not_fetched() {
    let dir = tempfile::tempdir().unwrap();
    repo_with_commit(dir.path());
    let steps = plan(dir.path(), 5, "", &"4".repeat(40));
    assert_eq!(steps.len(), 1, "{steps:#?}");
    assert!(
        steps[0].args[2].contains("refs/pull/5/head"),
        "only the head is fetched: {steps:#?}"
    );
}

/// A missing repository is not a panic: the plan simply asks for both.
#[test]
fn a_non_repository_plans_both_fetches() {
    let dir = tempfile::tempdir().unwrap();
    let steps = plan(dir.path(), 9, &"7".repeat(40), &"7".repeat(40));
    assert_eq!(steps.len(), 2, "{steps:#?}");
}

/// The outcome vocabulary is what the caller switches on, and each variant must
/// stay distinct: collapsing two of them would let a failed fetch look like a
/// successful one.
#[test]
fn the_four_outcomes_stay_distinct() {
    let unavailable = PrefetchOutcome::Unavailable {
        command: "git fetch origin x".to_owned(),
        reason: "network".to_owned(),
    };
    // A failure is the only outcome that carries a next action.
    assert!(unavailable.warning().is_some());
    // "Asked not to fetch" must never be indistinguishable from "fetched".
    assert_ne!(PrefetchOutcome::Disabled, PrefetchOutcome::AlreadyPresent);
    assert_ne!(PrefetchOutcome::Fetched, PrefetchOutcome::AlreadyPresent);
    assert_ne!(PrefetchOutcome::Disabled, PrefetchOutcome::Fetched);
}

/// A failure carries the command to run, so the warning is a next action rather
/// than a restatement of the symptom.
#[test]
fn an_unavailable_outcome_warns_with_the_command() {
    let outcome = PrefetchOutcome::Unavailable {
        command: "git fetch --no-tags origin deadbeef".to_owned(),
        reason: "base commit deadbeef: git fetch exited 128: could not read from remote".to_owned(),
    };
    let warning = outcome.warning().expect("a failure must warn");
    assert!(
        warning.contains("git fetch --no-tags origin deadbeef"),
        "{warning}"
    );
    assert!(warning.contains("could not read from remote"), "{warning}");
    assert!(warning.contains("retry"), "{warning}");

    // The usable outcomes stay silent: a successful prefetch is not news, and a
    // deliberately disabled one is the operator's own choice.
    assert!(PrefetchOutcome::AlreadyPresent.warning().is_none());
    assert!(PrefetchOutcome::Fetched.warning().is_none());
    assert!(PrefetchOutcome::Disabled.warning().is_none());
}

/// The bound is finite, so a stalled transport cannot hang a proof.
#[test]
fn the_fetch_bound_is_finite_and_short() {
    assert!(FETCH_TIMEOUT.as_secs() > 0);
    assert!(
        FETCH_TIMEOUT.as_secs() <= 120,
        "a proof step must not wait minutes: {FETCH_TIMEOUT:?}"
    );
}

/// The namespace is a remote-tracking one, which can never be the checked-out
/// ref — that is what makes writing it safe inside an authorization path.
#[test]
fn the_ref_namespace_cannot_be_a_checked_out_branch() {
    assert!(REF_PREFIX.starts_with("refs/remotes/"), "{REF_PREFIX}");
    assert!(!REF_PREFIX.starts_with("refs/heads/"), "{REF_PREFIX}");
    assert!(!REF_PREFIX.starts_with("refs/tags/"), "{REF_PREFIX}");
}

/// The environment override is a real bound, not a bypass.
///
/// The property that matters is that a bad value falls back to the documented
/// default instead of removing the bound: "no timeout" is the failure mode that
/// turns a stalled transport into a hung merge decision.
#[test]
fn the_timeout_override_never_removes_the_bound() {
    let default = FETCH_TIMEOUT;
    for bad in [
        None,
        Some(""),
        Some("0"),
        Some("-5"),
        Some("abc"),
        Some("1.5"),
        Some("  "),
    ] {
        assert_eq!(
            parse_timeout(bad),
            default,
            "{bad:?} must fall back to the bound, not disable it"
        );
    }
    // A valid value is honoured, including with surrounding whitespace.
    assert_eq!(parse_timeout(Some("7")), Duration::from_secs(7));
    assert_eq!(parse_timeout(Some(" 7\n")), Duration::from_secs(7));
    // The value is seconds, so a large one is still finite.
    assert_eq!(parse_timeout(Some("3600")), Duration::from_secs(3600));
}

/// Deepening is bounded in both directions.
///
/// The gap a pull request can open is unbounded, so the repair must be finite:
/// an unrelated history never connects, and an unbounded loop would download a
/// repository without ever answering the question. The *coverage* is what keeps
/// it useful — the attempts compound, so a fork point tens of commits back is
/// crossed in one round trip rather than one commit at a time.
#[test]
fn deepening_is_finite_but_covers_a_useful_gap() {
    const { assert!(MAX_DEPTHEN_STEPS > 0, "the repair must be attempted at all") };
    const { assert!(DEEPEN_INCREMENT > 0) };
    // Attempts deepen by growing multiples of the increment, so the total walk
    // is the triangular number, not the increment alone.
    let covered: u64 = (1..=u64::from(MAX_DEPTHEN_STEPS))
        .map(|step| u64::from(DEEPEN_INCREMENT) * step)
        .sum();
    assert!(
        covered >= 1000,
        "the repair should cross a realistic fork distance; it covers {covered} commits"
    );
    // ...and stays finite enough that a hostile repository cannot pin the run.
    const { assert!(MAX_DEPTHEN_STEPS <= 16, "attempts are round trips") };
}

// ---------------------------------------------------------------------------
// Concurrent stderr draining (#978)
//
// A fetch whose transport writes more than the pipe buffer to stderr used to
// block on write and never exit, because the reader started only after exit.
// These tests prove the drain runs concurrently from spawn, that the retained
// diagnostic is capped, and that a helper retaining the writer cannot hold the
// caller past the deadline. Each runs under an outer watchdog so a regression
// fails fast instead of hanging the suite.
// ---------------------------------------------------------------------------

#[cfg(unix)]
const WATCHDOG: Duration = Duration::from_secs(15);
#[cfg(unix)]
const ONE_MIB: usize = 1_000_000;

#[cfg(unix)]
fn sh(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    command
}

/// A verbose transport that exits zero must succeed, not time out.
///
/// Before the fix, the 1 `MiB` write filled the pipe, the child blocked on
/// write, and the wait loop hit the deadline. With a concurrent drain the
/// write completes and the exit is observed.
#[cfg(unix)]
#[test]
fn verbose_stderr_on_success_does_not_timeout() {
    let started = Instant::now();
    let result = run_command_bounded(
        sh(&format!("head -c {ONE_MIB} /dev/zero >&2; exit 0")),
        Duration::from_secs(5),
    );
    assert!(
        started.elapsed() < WATCHDOG,
        "outer watchdog: took {:?}",
        started.elapsed()
    );
    assert!(result.is_ok(), "expected success, got {result:?}");
}

/// A verbose transport that exits non-zero must report the original error.
///
/// The diagnostic keeps the first line within [`STDERR_CAP`] bytes; the rest
/// is drained and discarded so the writer never blocks.
#[cfg(unix)]
#[test]
fn verbose_stderr_on_failure_preserves_the_diagnostic() {
    let started = Instant::now();
    let result = run_command_bounded(
        sh(&format!(
            "echo 'fatal: the remote end hung up' >&2; head -c {ONE_MIB} /dev/zero >&2; exit 128"
        )),
        Duration::from_secs(5),
    );
    assert!(
        started.elapsed() < WATCHDOG,
        "outer watchdog: took {:?}",
        started.elapsed()
    );
    let error = result.expect_err("a non-zero exit must fail");
    assert!(
        error.contains("exited 128"),
        "the exit status must be preserved: {error}"
    );
    assert!(
        error.contains("fatal: the remote end hung up"),
        "the first stderr line must survive: {error}"
    );
    assert!(
        !error.contains("timed out"),
        "a verbose failure is not a timeout: {error}"
    );
}

/// A helper that inherits the stderr writer after the child exits must not
/// hold the caller past the deadline.
///
/// The parent writes a diagnostic and exits; the background helper keeps the
/// pipe open by sleeping. The reader thread stays blocked on read, but the
/// wait loop observes the parent's exit and returns without joining forever.
#[cfg(unix)]
#[test]
fn an_inherited_stderr_writer_does_not_block_the_result() {
    let started = Instant::now();
    // The parent exits immediately; the helper holds the write end of stderr.
    let result = run_command_bounded(
        sh("echo 'fatal: parent exiting' >&2; sleep 30 >&2 & exit 1"),
        Duration::from_secs(5),
    );
    let elapsed = started.elapsed();
    assert!(
        elapsed < WATCHDOG,
        "a retained writer must not hold the caller: took {elapsed:?}"
    );
    let error = result.expect_err("the parent exited non-zero");
    assert!(
        error.contains("exited 1"),
        "the parent's exit status must be reported: {error}"
    );
}

/// A child that never exits must still hit the deadline and be reaped.
#[cfg(unix)]
#[test]
fn a_stalled_child_times_out_and_is_cleaned_up() {
    let started = Instant::now();
    let result = run_command_bounded(sh("sleep 30"), Duration::from_secs(1));
    let elapsed = started.elapsed();
    assert!(elapsed < WATCHDOG, "outer watchdog: took {elapsed:?}");
    let error = result.expect_err("a stalled child must time out");
    assert!(
        error.contains("timed out after 1s"),
        "the timeout must be reported: {error}"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "cleanup must be prompt: took {elapsed:?}"
    );
}

/// The bounded drain retains at most `cap` bytes while consuming all input.
#[cfg(unix)]
#[test]
fn the_drain_caps_retained_bytes_but_consumes_everything() {
    let mut command = sh(&format!("head -c {ONE_MIB} /dev/zero >&2"));
    command.stderr(std::process::Stdio::piped());
    let mut child = command.spawn().expect("spawn");
    let captured = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let reader = drain_pipe_bounded(child.stderr.take(), STDERR_CAP, &captured);
    let status = child.wait().expect("wait");
    assert!(status.success());
    reader.join().expect("join");
    let buf = captured.lock().expect("lock");
    assert_eq!(
        buf.len(),
        STDERR_CAP,
        "exactly the cap is retained, not one byte more"
    );
}

/// The diagnostic formatting keeps the first line and drops the rest.
#[test]
fn the_diagnostic_keeps_only_the_first_line() {
    assert_eq!(format_diagnostic(b""), "");
    assert_eq!(format_diagnostic(b"   \n  "), "");
    assert_eq!(format_diagnostic(b"one line"), ": one line");
    assert_eq!(
        format_diagnostic(b"first line\nsecond line\nthird"),
        ": first line"
    );
}
