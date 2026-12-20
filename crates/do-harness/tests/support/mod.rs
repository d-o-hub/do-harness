//! Shared helpers for integration fixtures.
//!
//! Each test binary compiles its own copy of this module, so helpers used by
//! only some fixtures are legitimately dead in the others.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]
pub mod bin;
pub mod coverage;

use std::path::Path;
use std::process::Command;

/// Environment variables through which `git` selects which repository and
/// history it reads.
///
/// Git exports these to every hook, and `githooks(5)` documents clearing
/// exactly `git rev-parse --local-env-vars` before a hook invokes git on
/// another repository. This list is that output plus
/// `GIT_CEILING_DIRECTORIES`, `GIT_NAMESPACE`, and
/// `GIT_DISCOVERY_ACROSS_FILESYSTEM`, minus the `GIT_CONFIG*` trio — see
/// `GIT_VIEW_ENV_EXEMPT`. It mirrors `changes::GIT_VIEW_ENV`; the harness has
/// no library target, so the two are kept in step by
/// `hook_git_env::support_covers_gits_local_environment` and the harness's own
/// `changes::tests::git_view_env_covers_gits_local_environment`.
///
/// Left in place, `git init`/`git status`/`git log` silently target another
/// repository, or report a rewritten history, instead of the fixture — which
/// is how a local `git push` once failed on a test unrelated to the diff. The
/// generated scripts (`templates/scripts/check-*.sh`) clear the same set.
pub const GIT_VIEW_ENV: [&str; 16] = [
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
];

/// `GIT_CONFIG*` variables git also publishes as "local", deliberately kept:
/// they carry the caller's `-c` configuration instead of a repository
/// identity.
pub const GIT_VIEW_ENV_EXEMPT: [&str; 3] =
    ["GIT_CONFIG", "GIT_CONFIG_COUNT", "GIT_CONFIG_PARAMETERS"];

/// Removes [`GIT_VIEW_ENV`] from `command`.
pub fn clear_git_view(command: &mut Command) -> &mut Command {
    for key in GIT_VIEW_ENV {
        command.env_remove(key);
    }
    command
}

/// Fragments a refused `fork` or thread spawn leaves behind: `EAGAIN` reaches a
/// caller as "Resource temporarily unavailable (os error 11)" from a process and
/// as "failed to spawn thread" from a panic that tried to start one.
const EXHAUSTION_SIGNATURES: [&str; 3] = [
    "Resource temporarily unavailable",
    "os error 11",
    "failed to spawn",
];

/// The remedy named when a fixture cannot start a process or a thread.
///
/// The cause is environmental: a container whose PID 1 does not reap orphans
/// fills `pids.max` with zombies, so the next `fork` returns `EAGAIN`. No
/// workspace change supplies the fix, which is why a fixture must report the
/// process table instead of the behaviour it could not reach.
pub const EXHAUSTION_REMEDY: &str = "process-table exhaustion (EAGAIN, os error 11): raise the container's \
     `pids.max` or run under a reaping init, and see \
     .agents/skills/harness/references/dev-environment.md#process-table-exhaustion";

/// Whether `text` reports a refused process or thread spawn.
pub fn is_exhaustion(text: &str) -> bool {
    EXHAUSTION_SIGNATURES
        .iter()
        .any(|signature| text.contains(signature))
}

/// Spawns through `result`, naming [`EXHAUSTION_REMEDY`] when the fixture could
/// not start the child at all.
pub fn spawn_or_diagnose<T>(context: &str, result: std::io::Result<T>) -> T {
    match result {
        Ok(value) => value,
        Err(error)
            if error.kind() == std::io::ErrorKind::WouldBlock
                || is_exhaustion(&error.to_string()) =>
        {
            panic!("{context}: {EXHAUSTION_REMEDY}: {error}")
        }
        Err(error) => panic!("{context}: {error}"),
    }
}

/// Asserts a fixture child exited with one of `expected`, reporting a refused
/// spawn in its output as the environment's failure rather than the code's.
///
/// A child that reached the harness but could not start a worker thread — the
/// `pids.max` case — exits with neither a pass nor a fail, and its output names
/// the refusal; only a child that reports nothing of the kind is a defect in
/// the behaviour under test.
pub fn assert_exit(context: &str, code: Option<i32>, expected: &[i32], stdout: &str, stderr: &str) {
    if code.is_some_and(|code| expected.contains(&code)) {
        return;
    }
    assert!(
        !(is_exhaustion(stdout) || is_exhaustion(stderr)),
        "{context}: {EXHAUSTION_REMEDY}\nexit: {code:?}\n{stderr}\n{stdout}"
    );
    panic!("{context}:\nexit: {code:?}\n{stderr}\n{stdout}");
}

/// Removes inherited session state from a command a fixture spawns: the
/// [`GIT_VIEW_ENV`] view variables plus the outer cargo/coverage session.
///
/// cargo-llvm-cov instruments a build through an inherited `RUSTC_WRAPPER` and
/// target dir; left in place, a fixture's own `cargo llvm-cov nextest`
/// re-enters the outer session and dies with "Resource temporarily unavailable
/// (os error 11)", so `verify --strict` fails its coverage sensor under
/// `cargo llvm-cov` only. The profile path is redirected into the session's
/// profile directory so instrumented children neither write
/// `default_*.profraw` into the tree nor lose the lines they executed.
pub fn isolate_command(command: &mut Command) -> &mut Command {
    clear_git_view(command);
    for key in [
        "CARGO_TARGET_DIR",
        "CARGO_INCREMENTAL",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_LLVM_COV",
        "CARGO_LLVM_COV_TARGET_DIR",
        "RUSTC_WRAPPER",
        "CARGO_BUILD_RUSTC_WRAPPER",
        "RUSTC",
        "RUSTDOC",
        "RUSTFLAGS",
        "RUSTDOCFLAGS",
    ] {
        command.env_remove(key);
    }
    bin::redirect_profile(command);
    command.env("GIT_CONFIG_GLOBAL", "/dev/null");
    command
}

/// Builds a `do-harness --root <root>` command from the test binary's own
/// executable, with [`isolate_command`] applied.
///
/// Every fixture that drives the real CLI should start here: a nested
/// `do-harness` that inherits the outer cargo/coverage session is the failure
/// mode `nested-build-isolation` documents (it dies with `os error 11` under
/// `cargo llvm-cov` only), and one that inherits the outer git view can act on
/// the wrong repository.
pub fn harness(root: &Path) -> Command {
    let mut command = bin::harness();
    isolate_command(&mut command);
    command.arg("--root").arg(root);
    // Fixtures must never file real issues against the tool's own tracker.
    command.env("DO_HARNESS_AUTO_REPORT", "off");
    command
}

/// Runs a harness command, returning `(exit code, stdout, stderr)`.
///
/// `None` means "no exit status" — the process was killed by a signal — which
/// every caller must treat as a failure rather than as success.
pub fn run(cmd: &mut Command) -> (Option<i32>, String, String) {
    let output = spawn_or_diagnose("spawn do-harness", cmd.output());
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Runs `git <args>` in `root`, asserting success.
///
/// The fixture identity is pinned here rather than inherited from the host so a
/// commit works in a container with no global git config, and
/// `GIT_CONFIG_NOSYSTEM` keeps a machine-level config from changing what the
/// fixture commits.
pub fn git(root: &Path, args: &[&str]) {
    let status = spawn_or_diagnose(
        "spawn git",
        git_command(root)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status(),
    );
    assert!(
        status.success(),
        "git {args:?} failed in {}",
        root.display()
    );
}

/// Builds a `git` command rooted at `root` with [`GIT_VIEW_ENV`] removed.
///
/// Tests that create their own repositories must not inherit the view
/// variables, or `git init`/`git status` silently target the parent repository
/// instead of the fixture.
pub fn git_command(root: &Path) -> Command {
    let mut command = Command::new("git");
    command.env("GIT_CONFIG_GLOBAL", "/dev/null");
    command.current_dir(root);
    clear_git_view(&mut command);
    command
}

pub mod ci_explain;
#[cfg(unix)]
pub mod cleanup;
pub mod dora;
pub mod job;
pub mod pr_fetch;
pub mod pr_fetch_run;
pub mod pr_metrics;
pub mod pr_readiness;
pub mod pr_readiness_fixtures;
pub mod pr_sweep;
pub mod range_selection;
pub mod reuse;
pub mod timeline;
pub mod update_base;
