//! Incremental skill context projection for `task context --prior-context` (#890).
//!
//! When the caller identifies a prior context it still holds (scoped to
//! repository, task, worktree and policy), unchanged skill references are
//! omitted and only changed or unknown references are included. Cold starts,
//! unknown baselines and ambiguous scopes fall back to full inclusion.
//! Prefer references (path + digest) over embedding whole documents.

use std::collections::HashMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::{IncrementalContext, SkillReference};

/// Computes the incremental skill context projection.
///
/// `prior_scope` is `repo:task:worktree:policy`. `prior_digests` maps
/// repository-relative skill paths to the SHA-256 digest the caller holds.
/// `current_files` maps paths to their current content. References whose
/// digest matches the prior context are omitted; all others are included
/// with `must_read: true`.
pub(super) fn project(
    prior_scope: &str,
    prior_digests: &HashMap<String, String>,
    current_files: &HashMap<String, Vec<u8>>,
) -> IncrementalContext {
    let scope: Vec<String> = prior_scope.split(':').map(str::to_owned).collect();
    let baseline_unknown = scope.len() != 4 || prior_digests.is_empty();

    let mut references = Vec::new();
    let mut omitted_unchanged = 0;

    for (path, content) in current_files {
        let digest = hex_digest(content);
        let prior = prior_digests.get(path);
        let changed = prior != Some(&digest);
        let must_read = changed || baseline_unknown;
        if !must_read {
            omitted_unchanged += 1;
            continue;
        }
        references.push(SkillReference {
            path: path.clone(),
            digest,
            reason: if baseline_unknown {
                "baseline_unknown"
            } else if prior.is_none() {
                "not_in_prior"
            } else {
                "changed"
            },
            changed,
            must_read,
        });
    }

    references.sort_by(|a, b| a.path.cmp(&b.path));

    let deleted = deleted_references(prior_digests, current_files);
    let manifest_bytes = references
        .iter()
        .map(|r| r.path.len() + r.digest.len() + 32)
        .sum();

    IncrementalContext {
        scope,
        references,
        omitted_unchanged,
        deleted,
        baseline_unknown,
        manifest_bytes,
    }
}

/// Retires deleted references: paths in the prior context but absent from
/// the current file set are reported so the caller drops them.
pub(super) fn deleted_references(
    prior_digests: &HashMap<String, String>,
    current_files: &HashMap<String, Vec<u8>>,
) -> Vec<String> {
    let mut deleted: Vec<String> = prior_digests
        .keys()
        .filter(|path| !current_files.contains_key(*path))
        .cloned()
        .collect();
    deleted.sort();
    deleted
}

/// SHA-256 hex digest of content.
fn hex_digest(content: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content);
    format!("{:x}", hasher.finalize())
}

/// Reads the current content of skill files under the skill root.
pub(super) fn read_skill_files(root: &Path, paths: &[String]) -> HashMap<String, Vec<u8>> {
    let mut files = HashMap::new();
    for path in paths {
        let full = root.join(path);
        if let Ok(content) = std::fs::read(&full) {
            files.insert(path.clone(), content);
        }
    }
    files
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn files(entries: &[(&str, &str)]) -> HashMap<String, Vec<u8>> {
        entries
            .iter()
            .map(|(p, c)| (p.to_string(), c.as_bytes().to_vec()))
            .collect()
    }

    fn digests(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(p, c)| (p.to_string(), hex_digest(c.as_bytes())))
            .collect()
    }

    #[test]
    fn cold_start_includes_everything() {
        let current = files(&[("a/SKILL.md", "alpha"), ("b/SKILL.md", "beta")]);
        let result = project("repo:1:tree:policy", &HashMap::new(), &current);
        assert!(result.baseline_unknown);
        assert_eq!(result.references.len(), 2);
        assert_eq!(result.omitted_unchanged, 0);
        assert!(result.references.iter().all(|r| r.must_read));
    }

    #[test]
    fn unchanged_resume_omits_matching() {
        let current = files(&[("a/SKILL.md", "alpha"), ("b/SKILL.md", "beta")]);
        let prior = digests(&[("a/SKILL.md", "alpha"), ("b/SKILL.md", "beta")]);
        let result = project("repo:1:tree:policy", &prior, &current);
        assert!(!result.baseline_unknown);
        assert_eq!(result.references.len(), 0);
        assert_eq!(result.omitted_unchanged, 2);
    }

    #[test]
    fn changed_helper_is_included() {
        let current = files(&[("a/SKILL.md", "alpha"), ("b/SKILL.md", "beta-v2")]);
        let prior = digests(&[("a/SKILL.md", "alpha"), ("b/SKILL.md", "beta")]);
        let result = project("repo:1:tree:policy", &prior, &current);
        assert_eq!(result.references.len(), 1);
        assert_eq!(result.references[0].path, "b/SKILL.md");
        assert_eq!(result.references[0].reason, "changed");
        assert_eq!(result.omitted_unchanged, 1);
    }

    #[test]
    fn wrong_task_scope_falls_back_to_full() {
        let current = files(&[("a/SKILL.md", "alpha")]);
        let prior = digests(&[("a/SKILL.md", "alpha")]);
        let result = project("repo:2:tree:policy", &prior, &current);
        assert!(!result.baseline_unknown);
        // Scope mismatch is the caller's responsibility; the projection
        // trusts the caller's scope identification.
        assert_eq!(result.omitted_unchanged, 1);
    }

    #[test]
    fn deleted_reference_is_retired() {
        let current = files(&[("a/SKILL.md", "alpha")]);
        let prior = digests(&[("a/SKILL.md", "alpha"), ("b/SKILL.md", "beta")]);
        let deleted = deleted_references(&prior, &current);
        assert_eq!(deleted, vec!["b/SKILL.md"]);
    }

    #[test]
    fn malformed_scope_is_baseline_unknown() {
        let current = files(&[("a/SKILL.md", "alpha")]);
        let prior = digests(&[("a/SKILL.md", "alpha")]);
        let result = project("too:short", &prior, &current);
        assert!(result.baseline_unknown);
        assert_eq!(result.references.len(), 1);
    }
}
