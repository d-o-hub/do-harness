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

use super::{Config, parse_at, rust_default};

/// The configuration file's name inside a workspace root.
const FILE: &str = "do-harness.toml";

/// Reads the workspace configuration text; `None` when the optional file is absent.
///
/// One read, so every caller of a single command sees one snapshot of the file.
///
/// # Errors
///
/// Returns an error for any failure other than a missing file, naming the path.
pub(crate) fn read(root: &Path) -> Result<Option<String>> {
    let path = root.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => {
            Err(error).with_context(|| format!("failed to read config file {}", path.display()))
        }
    }
}

/// Parses configuration text under `root`, naming the file on failure.
///
/// # Errors
///
/// Returns an error when the text is not valid TOML or fails validation.
pub(crate) fn parse(root: &Path, text: &str) -> Result<Config> {
    parse_at(root, text)
        .with_context(|| format!("invalid config file {}", root.join(FILE).display()))
}

/// Loads the workspace configuration without entering a runtime.
///
/// # Errors
///
/// Returns an error when `do-harness.toml` exists but cannot be read or parsed.
pub fn load_sync(root: &Path) -> Result<Config> {
    let Some(text) = read(root)? else {
        return Ok(rust_default());
    };
    parse(root, &text)
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
