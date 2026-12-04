//! Coverage-profile hygiene for child processes the harness scrubs.
//!
//! An environment-scrubbing spawn site (`env_clear`, a sensor
//! `environment_allowlist`) drops `LLVM_PROFILE_FILE`. Under a coverage
//! session (`cargo llvm-cov`) the child is still instrumented, so the profile
//! runtime falls back to the default name in the child's working directory: a
//! `default_<signature>_<pid>.profraw` beside the sources whenever that
//! directory is the repository root. The `no_profraw_litter_beside_sources`
//! guard fails on that litter, and `verify --strict` promotes the failure into
//! a release-preflight stop.
//!
//! The child therefore belongs inside the session's profile directory, not on
//! the null device: a discarded profile keeps the tree clean but also throws
//! away what the child executed. The harness is exercised mostly through
//! children (`verify` under test, reviewer and sensor subprocesses), so
//! discarding them under-reports the tree the release preflight gates on 70%
//! line coverage — measured 2026-12-04 as 56.79% with the profiles discarded
//! against 84.76% with them collected.
//!
//! [`coverage_profile_redirect`] hands the child the session's own path when it
//! carries a `%p`/`%m` placeholder, so the file stays unique per process and
//! module, and otherwise derives a sibling pattern in the same directory.
//! `tests/support/bin.rs` applies the same rule to fixture spawns.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

/// Environment variable LLVM's profile runtime reads.
const LLVM_PROFILE_FILE: &str = "LLVM_PROFILE_FILE";

/// Filename pattern used when the session's own profile path carries no
/// placeholder of its own.
const CHILD_PROFILE_PATTERN: &str = "%p-%m.profraw";

/// Where an instrumented child writes when its profile path names no usable
/// directory.
#[cfg(windows)]
const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";

/// The profile redirect a spawn site must apply, if any.
///
/// `Some` only when the harness itself runs under instrumentation: an unset
/// `LLVM_PROFILE_FILE` means the child is not instrumented either, so the
/// ordinary spawn path is untouched.
#[must_use]
pub(crate) fn coverage_profile_redirect() -> Option<(&'static str, String)> {
    let value = std::env::var_os(LLVM_PROFILE_FILE)?;
    if value.is_empty() {
        return None;
    }
    Some((LLVM_PROFILE_FILE, child_profile(&value)))
}

fn child_profile(parent: &OsStr) -> String {
    child_profile_in(parent, std::env::current_dir().ok().as_deref())
}

/// The profile path an instrumented child of `parent` writes to.
///
/// A path that already carries `%p` or `%m` is handed down unchanged: LLVM
/// expands the placeholders in the child, so the file lands in the session's
/// profile directory under a name no sibling shares. A plain path is replaced
/// by [`CHILD_PROFILE_PATTERN`] in the same directory, resolved against `cwd`
/// because LLVM would otherwise resolve a relative path against whatever
/// directory the child runs in. A path with no directory component at all
/// falls back to the null device, which is the only case that discards the
/// profile.
fn child_profile_in(parent: &OsStr, cwd: Option<&Path>) -> String {
    let Some(text) = parent.to_str() else {
        return NULL_DEVICE.to_owned();
    };
    if text.contains("%p") || text.contains("%m") {
        return text.to_owned();
    }
    let Some(dir) = Path::new(text)
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
    else {
        return NULL_DEVICE.to_owned();
    };
    let dir = if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        let Some(cwd) = cwd else {
            return NULL_DEVICE.to_owned();
        };
        cwd.join(dir)
    };
    dir.join(CHILD_PROFILE_PATTERN)
        .to_string_lossy()
        .into_owned()
}

/// Applies [`coverage_profile_redirect`] to `command`.
pub(crate) fn redirect_coverage_profile(command: &mut Command) {
    if let Some((key, value)) = coverage_profile_redirect() {
        command.env(key, value);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{
        CHILD_PROFILE_PATTERN, LLVM_PROFILE_FILE, NULL_DEVICE, child_profile_in,
        redirect_coverage_profile,
    };
    use std::ffi::OsStr;
    use std::path::PathBuf;
    use std::process::Command;

    /// An absolute directory on every host, so the platform-neutral cases do
    /// not depend on what `/work` means.
    fn base() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn session_dir() -> PathBuf {
        base().join("target/llvm-cov-target")
    }

    #[test]
    fn a_session_path_with_a_placeholder_is_handed_down_unchanged() {
        let session = session_dir().join("session-%p-%m.profraw");
        let session = session.to_string_lossy().into_owned();
        assert_eq!(
            child_profile_in(OsStr::new(&session), Some(&base())),
            session,
            "the child must write where the session collects profiles"
        );
    }

    #[test]
    fn a_placeholder_free_session_path_keeps_the_child_in_the_same_directory() {
        let session = session_dir().join("session.profraw");
        assert_eq!(
            child_profile_in(session.as_os_str(), Some(&base())),
            session_dir()
                .join(CHILD_PROFILE_PATTERN)
                .to_string_lossy()
                .into_owned()
        );
    }

    #[test]
    fn a_relative_session_path_is_resolved_against_the_parent_directory() {
        assert_eq!(
            child_profile_in(
                OsStr::new("target/llvm-cov-target/session.profraw"),
                Some(&base())
            ),
            base()
                .join("target/llvm-cov-target")
                .join(CHILD_PROFILE_PATTERN)
                .to_string_lossy()
                .into_owned()
        );
    }

    #[test]
    fn a_session_path_without_a_directory_falls_back_to_the_null_device() {
        assert_eq!(
            child_profile_in(OsStr::new("session.profraw"), Some(&base())),
            NULL_DEVICE
        );
    }

    #[test]
    fn redirect_coverage_profile_adds_only_the_redirect() {
        let mut command = Command::new("echo");
        redirect_coverage_profile(&mut command);
        let envs: Vec<_> = command.get_envs().collect();
        match super::coverage_profile_redirect() {
            Some((key, value)) => {
                assert_eq!(
                    envs.len(),
                    1,
                    "an instrumented parent adds only the redirect"
                );
                assert_eq!(envs[0].0, OsStr::new(key));
                assert_eq!(envs[0].1, Some(OsStr::new(&value)));
                assert_eq!(key, LLVM_PROFILE_FILE);
            }
            None => assert!(
                envs.is_empty(),
                "an uninstrumented parent must not add environment entries"
            ),
        }
    }
}
