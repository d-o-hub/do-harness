//! Per-trial client-state isolation for the agent arm of `do-harness eval`.
//!
//! An agent trial runs a caller-supplied command inside the workspace sandbox,
//! so everything the caller's shell would inherit also reaches the evaluated
//! subject: `HOME` (client config, session history, remembered credentials),
//! ambient credential variables, and tool metadata unrelated to the task.
//! Each trial therefore starts from fresh client state: a per-sandbox `HOME`
//! and temp directory, and an environment rebuilt from scratch — `PATH`,
//! locale, and OS infrastructure only, plus credential names the caller
//! passed explicitly with `--agent-env` (#805).
//!
//! This is a *state* boundary, not a security one: the child process still
//! runs with the caller's privileges and can reach any path the caller can
//! (see the threat model). Both arms of a lift comparison get the same
//! treatment because they share the same run invocation, so the only
//! difference between them stays the guidance payload.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

/// The only isolation level this harness implements (#805).
///
/// The sandbox shapes the workspace and, for the agent arm, the client state
/// described above — but there is no syscall, network, or filesystem boundary
/// around the child process. The level is recorded in every JSON report so a
/// consumer never has to guess whether a run was contained: `trusted-local`
/// means exactly this, and never claims security isolation.
pub(in crate::eval) const TRUSTED_LOCAL: &str = "trusted-local";

/// Sandbox-relative directory that becomes the agent's per-trial `HOME`.
///
/// Dot-prefixed so it stays a hidden entry: language detection in the
/// workspace ignores hidden entries, so a fresh `HOME` cannot change what a
/// fixture that runs `init` would measure.
pub(in crate::eval) const HOME_DIR: &str = ".agent-home";

/// Sandbox-relative directory that becomes the agent's per-trial temp.
const TMP_DIR: &str = ".agent-tmp";

/// Validates the `--agent-env` names before any sandbox or trial is built.
///
/// Only names are accepted — a name with a value would put a credential into
/// argv or the fixture instead of the caller's environment, and an empty name
/// cannot name anything.
pub(in crate::eval) fn validate_allowed_env(names: &[String]) -> Result<()> {
    for name in names {
        if name.trim().is_empty() {
            bail!("--agent-env carries an empty name; each value must be a variable name");
        }
        if name.contains('=') || name.contains('\0') {
            bail!(
                "--agent-env accepts variable names only, not assignments; '{name}' carries a \
                 separator"
            );
        }
    }
    Ok(())
}

/// Gives `command` fresh client state under the sandbox `root`.
///
/// The inherited environment is rebuilt from the caller's own, so a variable
/// the caller did not name explicitly never reaches the agent: an ambient
/// credential or session token cannot leak into a trial, and two trials
/// cannot share client history. The harness's `DO_HARNESS_*` variables are
/// set by the caller of this function *after* the clear, so they stay the
/// contract the agent runs under and nothing else in the parent shell does.
pub(in crate::eval) fn isolate(
    command: &mut Command,
    root: &Path,
    allowed: &[String],
) -> Result<()> {
    let inherited: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    apply_isolation(command, root, allowed, &inherited)
}

/// Applies the client-state isolation from an inherited environment snapshot.
///
/// Split from [`isolate`] so a test can supply a synthetic parent
/// environment instead of mutating the process environment (forbidden by
/// `#![forbid(unsafe_code)]` in this crate): the scrub is observable by
/// spawning the built command, never by racing `std::env::set_var`.
pub(in crate::eval) fn apply_isolation(
    command: &mut Command,
    root: &Path,
    allowed: &[String],
    inherited: &[(OsString, OsString)],
) -> Result<()> {
    let home = root.join(HOME_DIR);
    let tmp = root.join(TMP_DIR);
    fs::create_dir_all(&home).with_context(|| format!("failed to create {}", home.display()))?;
    fs::create_dir_all(&tmp).with_context(|| format!("failed to create {}", tmp.display()))?;
    // Rebuild from an empty environment rather than removing names one by
    // one: a variable nobody remembered to classify cannot survive by
    // accident, so the keep-set is the whole contract.
    command.env_clear();
    for (name, value) in inherited {
        if keeps_inherited(name, allowed) {
            command.env(name, value);
        }
    }
    command.env("HOME", &home);
    command.env("TMPDIR", &tmp);
    if cfg!(windows) {
        // Windows programs read `USERPROFILE`, `TEMP`, and `TMP`; `HOME` is
        // kept as well because the command runs under bash, which maps it.
        command.env("USERPROFILE", &home);
        command.env("TEMP", &tmp);
        command.env("TMP", &tmp);
    }
    Ok(())
}

/// Whether an inherited variable survives the rebuild.
///
/// The keep-set is what an agent needs to execute at all: `PATH` resolves the
/// agent command, locale variables keep output parsing stable, and Windows
/// OS infrastructure is kept because its absence breaks process spawning
/// rather than isolating anything. Everything else — client config, session
/// state, ambient credentials, `DO_HARNESS_*` leftovers from the caller's
/// shell — is dropped unless the caller named it in `--agent-env`.
fn keeps_inherited(name: &OsStr, allowed: &[String]) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    if allowed.iter().any(|allowed| allowed == name) {
        return true;
    }
    if name.starts_with("LC_") {
        return true;
    }
    matches!(
        name,
        "PATH" | "LANG" | "TZ" | "SYSTEMROOT" | "SYSTEMDRIVE" | "COMSPEC" | "PATHEXT"
    )
}

#[cfg(test)]
#[path = "agent_state_tests.rs"]
mod tests;
