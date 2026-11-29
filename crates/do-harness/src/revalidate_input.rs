//! Typed external revalidation input (#640): an observed change delivered
//! by a trigger outside the repository.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use crate::CliError;

/// Schema version of the external revalidation input this binary understands.
pub(crate) const INPUT_SCHEMA_VERSION: u32 = 1;

/// A typed observation delivered by an external trigger (#640).
///
/// The payload is a hint about which facts to refresh, never a trusted
/// authorization: it carries an optional workspace revision, the observed
/// changed paths, and whether that inventory is provably complete. An
/// incomplete inventory conservatively requires the full configured set.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevalidationInput {
    /// Input schema version; a newer version fails closed.
    schema_version: u32,
    /// Observed workspace revision, if the trigger knows one.
    #[serde(default)]
    workspace_revision: Option<String>,
    /// Repository-relative paths the trigger observed as changed.
    #[serde(default)]
    changed_paths: Vec<String>,
    /// True only when the trigger can prove its path inventory is complete.
    #[serde(default)]
    changed_paths_complete: bool,
}

impl RevalidationInput {
    /// Observed changed paths, in declaration order.
    #[must_use]
    pub fn changed_paths(&self) -> &[String] {
        &self.changed_paths
    }

    /// Whether the inventory is provably complete.
    #[must_use]
    pub fn paths_complete(&self) -> bool {
        self.changed_paths_complete
    }

    /// Observed workspace revision, when the input carried one.
    #[must_use]
    pub fn workspace_revision(&self) -> Option<&str> {
        self.workspace_revision.as_deref()
    }
}

/// Reads and validates an external input file, resolving a relative path
/// against `root`. Paths must be unique literal repository-relative files:
/// an event naming a glob, an absolute path, or a parent traversal is
/// malformed, not evidence. A newer schema version fails closed.
///
/// # Errors
///
/// Returns a usage error when the file cannot be read or parsed, carries an
/// unsupported schema version, or names a non-literal path.
pub fn load_input(root: &Path, path: &Path) -> std::result::Result<RevalidationInput, CliError> {
    let resolved = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let bytes = std::fs::read(&resolved).map_err(|error| {
        CliError::Usage(anyhow::anyhow!(
            "cannot read revalidation input {}: {error}",
            resolved.display()
        ))
    })?;
    let input: RevalidationInput = serde_json::from_slice(&bytes).map_err(|error| {
        CliError::Usage(anyhow::anyhow!(
            "invalid revalidation input {}: {error}",
            resolved.display()
        ))
    })?;
    if input.schema_version != INPUT_SCHEMA_VERSION {
        return Err(CliError::Usage(anyhow::anyhow!(
            "unsupported revalidation input schema version {} (this binary understands {INPUT_SCHEMA_VERSION})",
            input.schema_version
        )));
    }
    let mut seen = BTreeSet::new();
    for path in &input.changed_paths {
        let literal = !path.is_empty()
            && !path.contains(['*', '?', '[', ']', '{', '}', '\\'])
            && std::path::Path::new(path)
                .components()
                .all(|component| matches!(component, std::path::Component::Normal(_)));
        if !literal || !seen.insert(path.clone()) {
            return Err(CliError::Usage(anyhow::anyhow!(
                "changed paths must be unique literal repository-relative files: {path}"
            )));
        }
    }
    Ok(input)
}
