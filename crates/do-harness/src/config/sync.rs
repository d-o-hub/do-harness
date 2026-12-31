//! Synchronous load of `do-harness.toml` (#891).
//!
//! `pr` subcommands are dispatched *inside* the async runtime, so a nested
//! `block_on` there would panic. They only need the declaration tables, never a
//! sensor definition, so the file is parsed synchronously and the result is
//! identical to [`super::load`] for every key they read.
//!
//! The fallback rule is the one the async loader applies, and only that one: a
//! **missing optional file** selects the built-in Rust pack. Every other read
//! failure — invalid UTF-8, a directory named `do-harness.toml`, a permission
//! error — is a configuration error. Defaulting there would run a command under
//! a policy the repository never resolved, and the default is the safe value, so
//! the mistake would be silent rather than visible.

use std::path::Path;

use anyhow::{Context, Result};

use super::{Config, invalid_config_message, parse_at, rust_default};

/// The configuration file's name inside a workspace root.
const FILE: &str = "do-harness.toml";

/// Read and validate a single snapshot, retaining the text for policy provenance.
/// Only a missing implicit file may select the built-in defaults.
pub(crate) fn read(root: &Path, explicit: Option<&Path>) -> Result<Option<(Config, String)>> {
    let default = root.join(FILE);
    let path = explicit.unwrap_or(&default);
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && explicit.is_none() => {
            return Ok(None);
        }
        Err(error) => {
            return Err(error)
                .with_context(|| format!("failed to read config file {}", path.display()));
        }
    };
    let cfg = parse_at(root, &text).with_context(|| invalid_config_message(path))?;
    Ok(Some((cfg, text)))
}

/// Loads the workspace configuration without entering a runtime.
///
/// # Errors
///
/// Returns an error when `do-harness.toml` exists but cannot be read or parsed.
pub fn load_sync(root: &Path) -> Result<Config> {
    let Some((cfg, _)) = read(root, None)? else {
        return Ok(rust_default());
    };
    Ok(cfg)
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
