//! Synchronous policy loading shared by task freshness and context assembly.

use std::path::Path;

use crate::config::{Config, parse_at, rust_default};

/// Why `do-harness.toml` could not be turned into a [`Config`].
#[derive(Debug)]
pub(crate) enum PolicyError {
    /// The file exists but could not be read.
    Unreadable(std::io::Error),
    /// The file is not valid UTF-8.
    Encoding(std::str::Utf8Error),
    /// The file did not parse or validate; keeps the underlying cause.
    Invalid(anyhow::Error),
}

impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "cannot read verification policy: {error}"),
            Self::Encoding(error) => {
                write!(f, "invalid verification policy encoding: {error}")
            }
            Self::Invalid(error) => write!(f, "invalid verification policy: {error:#}"),
        }
    }
}

impl std::error::Error for PolicyError {}

/// Reads `root/do-harness.toml`, returning the config and the exact bytes it
/// came from. A missing file yields the Rust default and no bytes.
///
/// # Errors
///
/// Returns [`PolicyError`] when the file is unreadable, not UTF-8, or invalid.
pub(crate) fn load_or_default(root: &Path) -> Result<(Config, Option<Vec<u8>>), PolicyError> {
    let bytes = match std::fs::read(root.join("do-harness.toml")) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((rust_default(), None));
        }
        Err(error) => return Err(PolicyError::Unreadable(error)),
    };
    let text = std::str::from_utf8(&bytes).map_err(PolicyError::Encoding)?;
    let cfg = parse_at(root, text).map_err(PolicyError::Invalid)?;
    Ok((cfg, Some(bytes)))
}

#[cfg(test)]
#[path = "policy_load_tests.rs"]
mod tests;
