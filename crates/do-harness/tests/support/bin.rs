//! Spawn helper for tests that run the `do-harness` binary built for this suite.
//!
//! Every spawn must redirect LLVM's profile output. A child that starts without
//! `LLVM_PROFILE_FILE` under instrumentation writes
//! `default_<signature>_<pid>.profraw` into its working directory, which for
//! these tests is the repository root, and `no_profraw_litter_beside_sources`
//! fails. The redirect is unconditional rather than gated on the parent already
//! having a profile path, so it survives a parent that scrubbed the variable.
//! LLVM ignores the variable in a binary that was not instrumented, so the
//! plain suite is unaffected.

#![allow(dead_code)]

use std::process::Command;

#[cfg(windows)]
pub const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
pub const NULL_DEVICE: &str = "/dev/null";

/// A command for `program` with the same coverage redirect as [`harness`].
///
/// Use it for a wrapper that runs the harness itself, such as a shell script
/// given the binary through `DO_HARNESS_BIN` or a `git` that triggers a hook:
/// the redirect has to ride on the process that starts the instrumented child.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command.env("LLVM_PROFILE_FILE", NULL_DEVICE);
    command
}

/// A command for the `do-harness` binary with coverage profiles redirected away
/// from the working tree.
pub fn harness() -> Command {
    command(env!("CARGO_BIN_EXE_do-harness"))
}
