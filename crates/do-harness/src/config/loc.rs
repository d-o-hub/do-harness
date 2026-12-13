//! The `[loc]` table: which sources `do-harness loc` measures.
//!
//! A repository whose sources are not under `src/` and `crates/` had to repeat
//! the same `--dir`/`--ext` flags on every invocation, and a configured sensor
//! buried the declaration in an `argv` string. The table records the scope once,
//! in the file adopters already keep, and the command reads it.

use serde::{Deserialize, Serialize};

/// Declared source scope for `do-harness loc`.
///
/// Both fields are optional and independently honored: a repository that only
/// needs extra roots keeps the default extensions, and vice versa. An empty
/// table is the same as no table at all.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LocConfig {
    /// Directories to scan, relative to the workspace root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roots: Vec<String>,
    /// File extensions to measure, without the leading dot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exts: Vec<String>,
}

impl LocConfig {
    /// Whether the table declares nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty() && self.exts.is_empty()
    }
}
