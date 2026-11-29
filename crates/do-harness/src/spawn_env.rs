//! Coverage-profile hygiene for child processes the harness scrubs.
//!
//! An environment-scrubbing spawn site (`env_clear`, a sensor
//! `environment_allowlist`) drops `LLVM_PROFILE_FILE`. Under a coverage
//! session (`cargo llvm-cov`) the child is still instrumented, so the profile
//! runtime falls back to the default name in the child's working directory: a
//! `default_<signature>_<pid>.profraw` beside the sources whenever that
//! directory is the repository root. The `no_profraw_litter_beside_sources`
//! guard fails on that litter, and `verify --strict` promotes the failure into
//! a release-preflight stop — every scheduled and release coverage run failed
//! this way once design reviews began spawning reviewer children under the
//! instrumented suite. A spawn site that scrubs the environment must redirect
//! the profile instead of dropping it, the way `tests/support` already does
//! for fixture children.

use std::process::Command;

/// Environment variable LLVM's profile runtime reads.
const LLVM_PROFILE_FILE: &str = "LLVM_PROFILE_FILE";

/// Where an instrumented scrubbed child writes its profile instead of its
/// working directory.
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
pub(crate) fn coverage_profile_redirect() -> Option<(&'static str, &'static str)> {
    redirect_for(std::env::var_os(LLVM_PROFILE_FILE).is_some_and(|v| !v.is_empty()))
}

fn redirect_for(instrumented: bool) -> Option<(&'static str, &'static str)> {
    instrumented.then_some((LLVM_PROFILE_FILE, NULL_DEVICE))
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

    use super::{LLVM_PROFILE_FILE, NULL_DEVICE, redirect_for};
    use std::process::Command;

    #[test]
    fn an_instrumented_child_is_redirected_to_the_null_device() {
        let Some((key, value)) = redirect_for(true) else {
            panic!("redirect under instrumentation");
        };
        assert_eq!(key, LLVM_PROFILE_FILE);
        assert_eq!(value, NULL_DEVICE);
    }

    #[test]
    fn an_ordinary_child_is_untouched() {
        assert!(redirect_for(false).is_none());
    }

    #[test]
    fn redirect_coverage_profile_adds_only_the_redirect() {
        let mut command = Command::new("echo");
        super::redirect_coverage_profile(&mut command);
        let envs: Vec<_> = command.get_envs().collect();
        match super::coverage_profile_redirect() {
            Some((key, value)) => {
                assert_eq!(
                    envs.len(),
                    1,
                    "an instrumented parent adds only the redirect"
                );
                assert_eq!(envs[0].0, std::ffi::OsStr::new(key));
                assert_eq!(envs[0].1, Some(std::ffi::OsStr::new(value)));
            }
            None => assert!(
                envs.is_empty(),
                "an uninstrumented parent must not add environment entries"
            ),
        }
    }
}
