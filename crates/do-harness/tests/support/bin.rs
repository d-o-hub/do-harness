//! Spawn helper for tests that run the `do-harness` binary built for this suite.
//!
//! Every spawn must place LLVM's profile output inside the coverage session's
//! profile directory. A child that starts without `LLVM_PROFILE_FILE` under
//! instrumentation writes `default_<signature>_<pid>.profraw` into its working
//! directory, which for these tests is the repository root, and
//! `no_profraw_litter_beside_sources` fails. Pointing the child at the null
//! device keeps that guard quiet but discards its execution, and the harness is
//! exercised mostly through these children — measured 2026-12-04 as 56.79%
//! line coverage with the profiles discarded against 84.76% with them
//! collected. The redirect therefore reuses the session's own profile path, and
//! falls back to the null device only when the parent carries none (the plain
//! suite), where LLVM ignores the variable anyway.
//!
//! `crate::spawn_env` applies the same rule inside the harness itself.

#![allow(dead_code)]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
pub const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
pub const NULL_DEVICE: &str = "/dev/null";

/// Filename pattern used when the session's own profile path carries no
/// placeholder of its own.
pub const CHILD_PROFILE_PATTERN: &str = "%p-%m.profraw";

/// Points `command`'s LLVM profile output at the coverage session's profile
/// directory.
///
/// The redirect is applied unconditionally rather than gated on the child
/// inheriting the variable, because the point is to survive a parent that
/// scrubbed it.
pub fn redirect_profile(command: &mut Command) -> &mut Command {
    let parent = std::env::var_os("LLVM_PROFILE_FILE");
    let value = match parent.as_deref() {
        Some(parent) if !parent.is_empty() => child_profile(parent),
        _ => NULL_DEVICE.to_owned(),
    };
    command.env("LLVM_PROFILE_FILE", value)
}

/// A command for `program` with the same coverage redirect as [`harness`].
///
/// Use it for a wrapper that runs the harness itself, such as a shell script
/// given the binary through `DO_HARNESS_BIN` or a `git` that triggers a hook:
/// the redirect has to ride on the process that starts the instrumented child.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    redirect_profile(&mut command);
    command
}

/// A command for the `do-harness` binary with coverage profiles kept inside the
/// session's profile directory.
pub fn harness() -> Command {
    command(env!("CARGO_BIN_EXE_do-harness"))
}

/// A `Command` for bash, resolved the way the harness resolves it.
///
/// On Windows a bare `bash` on `PATH` can be the WSL launcher stub, which exits
/// non-zero with an empty diagnostic, so the well-known Git Bash locations win
/// first (the same candidate order as `src/shell.rs`); other platforms always
/// use `bash`.
pub fn bash() -> Command {
    Command::new(bash_program())
}

/// The `bash` executable to invoke, or the bare name when no Git Bash exists.
fn bash_program() -> PathBuf {
    if !cfg!(windows) {
        return PathBuf::from("bash");
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(base) = std::env::var_os(var) {
            roots.push(PathBuf::from(base).join("Git"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Programs").join("Git"));
    }
    for root in roots {
        for sub in ["bin", "usr/bin"] {
            let candidate = root.join(sub).join("bash.exe");
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from("bash")
}

fn child_profile(parent: &OsStr) -> String {
    child_profile_in(parent, std::env::current_dir().ok().as_deref())
}

/// The profile path an instrumented child of `parent` writes to.
///
/// A path that already carries `%p` or `%m` is handed down unchanged, so the
/// child writes where the session collects profiles. A plain path is replaced
/// by [`CHILD_PROFILE_PATTERN`] in the same directory, resolved against `cwd`
/// because LLVM would otherwise resolve a relative path against whatever
/// directory the child runs in.
pub fn child_profile_in(parent: &OsStr, cwd: Option<&Path>) -> String {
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
