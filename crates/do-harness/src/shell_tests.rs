//! Tests for `crates/do-harness/src/shell.rs`, split out to keep that file under the 500-line ceiling.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// The retry predicate must not swallow unrelated launch errors: only the
/// transient busy condition is retried. Built from `ErrorKind` directly so
/// the assertion holds on every platform, including Windows where a raw
/// error code of 26 means something else entirely.
#[test]
fn only_executable_file_busy_is_retried() {
    assert!(is_executable_busy(&std::io::Error::new(
        std::io::ErrorKind::ExecutableFileBusy,
        "busy"
    )));
    assert!(!is_executable_busy(&std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "missing"
    )));
    assert!(!is_executable_busy(&std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "denied"
    )));
    assert!(!is_executable_busy(&std::io::Error::new(
        std::io::ErrorKind::Interrupted,
        "interrupted"
    )));
}

/// `ETXTBSY` is the unix spelling of the race; this is the mapping the
/// predicate relies on, asserted only on unix because raw error 26 is a
/// *different* code on Windows.
#[cfg(unix)]
#[test]
fn unix_text_file_busy_maps_to_executable_file_busy() {
    /// `ETXTBSY` on Linux/macOS (`asm-generic/errno.h`: ETXTBSY = 26).
    const TXTBSY: i32 = 26;
    assert!(is_executable_busy(&std::io::Error::from_raw_os_error(
        TXTBSY
    )));
}

/// The retry runs the closure again only while it reports the transient
/// condition, and returns the first non-busy result unchanged.
#[test]
fn retry_repeats_only_while_busy_then_succeeds() {
    let mut calls = 0;
    let out = retry_executable_busy(|| {
        calls += 1;
        if calls < 3 {
            Err(std::io::Error::new(
                std::io::ErrorKind::ExecutableFileBusy,
                "busy",
            ))
        } else {
            Ok(calls)
        }
    })
    .unwrap();
    assert_eq!(out, 3);
    assert_eq!(calls, 3);
}

/// A non-busy error is returned on the first attempt without retrying, so
/// a real failure is never delayed or masked.
#[test]
fn retry_does_not_repeat_a_permanent_error() {
    let mut calls = 0;
    let err = retry_executable_busy::<()>(|| {
        calls += 1;
        Err(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
    })
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(calls, 1);
}

/// Every candidate is a `bash.exe` beneath a `Git` root, and the list is
/// built from the documented Windows environment roots. The env vars do
/// not exist on a POSIX test host, so this asserts the *shape* rather than
/// host-specific paths.
#[test]
fn windows_candidates_are_bash_exes_under_git_roots() {
    let candidates = windows_bash_candidates();
    assert!(
        candidates
            .iter()
            .all(|c| c.extension().is_some_and(|e| e == "exe")),
        "{candidates:?}"
    );
    assert!(
        candidates
            .iter()
            .all(|c| c.to_string_lossy().contains("Git")),
        "{candidates:?}"
    );
    // Each Git root contributes both bin/ and usr/bin/ variants, so the
    // count is even and non-empty whenever any root variable is set.
    assert_eq!(candidates.len() % 2, 0, "{candidates:?}");
    if !candidates.is_empty() {
        assert!(candidates.len() >= 2, "{candidates:?}");
    }
}

/// On this (non-Windows) host the resolver must yield plain `bash`, and a
/// `Command` built from it must be runnable.
#[test]
fn bash_program_is_usable_on_posix() {
    if cfg!(windows) {
        return;
    }
    assert_eq!(bash_program(), PathBuf::from("bash"));
    let out = bash().arg("-c").arg("exit 0").output().unwrap();
    assert!(out.status.success());
}

/// The fallback predicate distinguishes the POSIX permission case. On
/// Windows every direct-exec failure qualifies, which is what makes the
/// walkthrough runner fall back instead of failing outright.
#[test]
fn fallback_predicate_handles_both_platforms() {
    let denied = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "not executable");
    let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
    assert!(needs_bash_fallback(&denied));
    if cfg!(windows) {
        // Windows cannot exec shebang scripts at all, so NotFound (or the
        // bad-exec-format error) must also fall back.
        assert!(needs_bash_fallback(&missing));
    } else {
        assert!(!needs_bash_fallback(&missing));
    }
}

/// `shell::command` must produce a runnable command for an ordinary
/// program on every platform, so the `.cmd`-shim path never regresses the
/// common case.
#[test]
fn command_runs_a_plain_program() {
    let out = command("echo", &["shim-probe".to_owned()])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("shim-probe"));
}

/// Names that already carry an extension never resolve through the shim
/// path, so an exact path or an `.exe` always wins over a PATH search.
///
/// The positive case is environment-dependent (nvm installs `npm.cmd` even
/// on Linux so one tree serves both platforms), so this asserts the
/// invariant rather than host specifics: any hit must be an actual
/// `.cmd`/`.bat` file.
#[test]
fn batch_shim_lookup_only_matches_real_batch_files() {
    assert!(windows_batch_shim("node.exe").is_none());
    // Absolute and slash-containing names bypass the PATH search entirely.
    assert!(windows_batch_shim("/usr/bin/node").is_none());
    assert!(windows_batch_shim("./npm").is_none());
    for name in ["npm", "npx", "pnpm", "definitely-absent-tool"] {
        if let Some(found) = windows_batch_shim(name) {
            assert!(found.is_file(), "{found:?}");
            assert!(
                matches!(
                    found.extension().and_then(|e| e.to_str()),
                    Some("cmd" | "bat")
                ),
                "{found:?}"
            );
        }
    }
}

/// The kernel's ` (deleted)` marker is stripped to the path the relink
/// replaced, which is what keeps a self-reference on this workspace's
/// build after the `test` sensor relinks the binary mid-run (#684).
#[test]
fn deleted_executable_marker_strips_to_the_replaced_path() {
    let path = Path::new("/work/target/debug/do-harness (deleted)");
    assert_eq!(
        strip_deleted_marker(path),
        Some(PathBuf::from("/work/target/debug/do-harness"))
    );
    // An ordinary path carries no marker, so nothing is stripped and the
    // caller must not treat it as a replacement.
    assert_eq!(
        strip_deleted_marker(Path::new("/work/target/debug/do-harness")),
        None
    );
    // Only a trailing marker counts: a directory named that way keeps its
    // name, and a partial suffix is not a kernel marker.
    assert_eq!(
        strip_deleted_marker(Path::new("/work/(deleted)/do-harness")),
        None
    );
    assert_eq!(
        strip_deleted_marker(Path::new("/work/target/debug/do-harness (deleted) extra")),
        None
    );
}

/// A running test binary is not mid-relink, so the self-reference resolves
/// to the executable itself: the helper must not disturb the ordinary case
/// every platform hits.
#[test]
fn a_live_executable_resolves_to_itself() {
    // Reading the test binary's own path is the point of this assertion and
    // not a security boundary: nothing is executed from it, and the process
    // is already running from that path.
    // nosemgrep: rust.lang.security.current-exe.current-exe
    let running = std::env::current_exe().expect("test binary path");
    assert_eq!(self_executable(), Some(running));
}
