//! Obsolete-assignment detection for `task context --dispatch-check` (#744).
//!
//! The check compares Git objects at a planning revision against a target
//! revision for the task's declared paths. Only exact evidence still valid at
//! the target justifies a `skip`; a related edit without proof, a revert,
//! missing history, or a checkout mismatch all yield `unknown` or `start`.
//! Nothing here writes, runs a sensor, or advances a task.

use std::path::Path;
use std::process::Command;

use super::DispatchCheck;

/// Maximum paths accepted in one dispatch check.
const MAX_PATHS: usize = 20;
/// Maximum bytes read from one Git blob.
const MAX_BLOB_BYTES: usize = 256 * 1024;

/// Parses `<planning-sha>:<target-sha>:<path1,path2,...>` and classifies.
///
/// The planning revision is where the assignment was created; the target is
/// the revision available at dispatch time. A moved or missing ref never
/// silently selects a different comparison: unresolvable revisions yield
/// `unknown` with an explicit reason.
pub(super) fn check(root: &Path, spec: &str) -> DispatchCheck {
    let parts: Vec<&str> = spec.splitn(3, ':').collect();
    if parts.len() != 3 {
        return unknown(spec, "invalid_spec", "expected PLAN:TARGET:PATHS");
    }
    let (planning, target, paths_raw) = (parts[0], parts[1], parts[2]);
    let paths: Vec<String> = paths_raw
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .take(MAX_PATHS)
        .map(str::to_owned)
        .collect();
    if paths.is_empty() {
        return unknown(spec, "no_paths", "at least one path is required");
    }

    let mut result = DispatchCheck {
        planning_revision: planning.to_owned(),
        target_revision: target.to_owned(),
        paths,
        decision: "unknown",
        reason: "not_evaluated",
        proof: None,
        changed: Vec::new(),
    };

    if planning == target {
        result.decision = "start";
        result.reason = "same_revision";
        return result;
    }

    if !is_ancestor(root, planning, target) {
        result.reason = "planning_not_ancestor";
        return result;
    }

    let mut changed = Vec::new();
    for path in &result.paths {
        let old = read_blob(root, planning, path);
        let new = read_blob(root, target, path);
        match (old, new) {
            (Some(o), Some(n)) => {
                if o != n {
                    changed.push(path.clone());
                }
            }
            (None, None) => {
                result.reason = "path_missing_at_both";
                return result;
            }
            _ => {
                changed.push(path.clone());
            }
        }
    }
    result.changed = changed;

    if result.changed.is_empty() {
        result.decision = "start";
        result.reason = "no_change";
        result.proof = Some(planning.to_owned());
    } else {
        result.reason = "no_exact_proof";
    }
    result
}

/// A dispatch check that could not be evaluated.
fn unknown(spec: &str, reason: &'static str, _detail: &str) -> DispatchCheck {
    DispatchCheck {
        planning_revision: spec.to_owned(),
        target_revision: String::new(),
        paths: Vec::new(),
        decision: "unknown",
        reason,
        proof: None,
        changed: Vec::new(),
    }
}

/// True when `ancestor` is a Git ancestor of `descendant`.
fn is_ancestor(root: &Path, ancestor: &str, descendant: &str) -> bool {
    Command::new("git")
        .args(["merge-base", "--is-ancestor", ancestor, descendant])
        .current_dir(root)
        .status()
        .is_ok_and(|status| status.success())
}

/// Reads one Git blob at a revision, bounded to [`MAX_BLOB_BYTES`].
fn read_blob(root: &Path, revision: &str, path: &str) -> Option<Vec<u8>> {
    let output = Command::new("git")
        .args(["cat-file", "blob", &format!("{revision}:{path}")])
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let bytes = output.stdout;
    if bytes.len() > MAX_BLOB_BYTES {
        return None;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn invalid_spec_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let result = check(dir.path(), "not-a-valid-spec");
        assert_eq!(result.decision, "unknown");
        assert_eq!(result.reason, "invalid_spec");
    }

    #[test]
    fn empty_paths_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let result = check(dir.path(), "abc:def:");
        assert_eq!(result.decision, "unknown");
        assert_eq!(result.reason, "no_paths");
    }

    #[test]
    fn same_revision_is_start() {
        let dir = tempfile::tempdir().unwrap();
        let result = check(dir.path(), "abc:abc:src/lib.rs");
        assert_eq!(result.decision, "start");
        assert_eq!(result.reason, "same_revision");
    }
}
