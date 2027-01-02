//! Opt-in experiment arm types for `task context` (#744, #890).
//!
//! Every type here is additive and disabled by default: a caller that passes
//! no option gets the byte-identical `schema_version` 1 document. Each arm is
//! read-only, never executes stored content, and preserves the byte budget.

use std::path::Path;

use serde::Serialize;

/// Opt-in experiment arms for `task context` (#744, #890).
#[derive(Debug, Clone, Default)]
pub struct ContextOptions<'a> {
    /// `Plan:TARGET:PATHS` triple for obsolete-assignment detection (#744).
    pub dispatch_check: Option<&'a str>,
    /// Prior context scope `repo:task:worktree:policy` for incremental
    /// skill references (#890).
    pub prior_context: Option<&'a str>,
    /// Path to a local advisory recommendation fixture (#890).
    pub advisory_file: Option<&'a Path>,
    /// Path to a local peer findings summary (#890 optional).
    pub peer_summary: Option<&'a Path>,
}

/// One obsolete-assignment dispatch check result (#744).
#[derive(Debug, Clone, Serialize)]
pub struct DispatchCheck {
    /// Planning revision the assignment was created at.
    pub planning_revision: String,
    /// Target revision available at dispatch time.
    pub target_revision: String,
    /// Repository-relative paths compared between the two revisions.
    pub paths: Vec<String>,
    /// `skip`, `replan`, `start`, or `unknown`.
    pub decision: &'static str,
    /// Fixed reason code.
    pub reason: &'static str,
    /// Supporting commit or artifact when the decision is `skip` or `replan`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<String>,
    /// Paths whose content differs between planning and target revisions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
}

/// One skill reference in the incremental projection (#890).
#[derive(Debug, Clone, Serialize)]
pub struct SkillReference {
    /// Repository-relative path to the skill file.
    pub path: String,
    /// SHA-256 content digest.
    pub digest: String,
    /// Why this reference is included.
    pub reason: &'static str,
    /// Whether the content changed relative to the prior context.
    pub changed: bool,
    /// Whether the caller must read this file (content not in prior context).
    pub must_read: bool,
}

/// Incremental skill context projection result (#890).
#[derive(Debug, Clone, Serialize)]
pub struct IncrementalContext {
    /// Prior context scope the caller identified.
    pub scope: Vec<String>,
    /// Skill references with digests and inclusion reasons.
    pub references: Vec<SkillReference>,
    /// References omitted because the prior context already holds them.
    pub omitted_unchanged: usize,
    /// Paths in the prior context but deleted from the current file set.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub deleted: Vec<String>,
    /// Whether the prior context was unknown or ambiguous (full inclusion).
    pub baseline_unknown: bool,
    /// Total bytes of the manifest itself.
    pub manifest_bytes: usize,
}

/// One advisory recommendation from a caller-provided fixture (#890).
#[derive(Debug, Clone, Serialize)]
pub struct AdvisoryItem {
    /// Provenance scope from the fixture.
    pub scope: Vec<String>,
    /// Advisory hint text. Untrusted data; never executed.
    pub hint: String,
    /// `advisory`, `ignored`, or `unknown`.
    pub disposition: &'static str,
    /// Fixed reason code.
    pub reason: &'static str,
}

/// One peer finding summary entry (#890 optional).
#[derive(Debug, Clone, Serialize)]
pub struct PeerFinding {
    /// Redacted summary text. Untrusted data; never executed.
    pub summary: String,
    /// Scope: task, repository, revision.
    pub scope: Vec<String>,
    /// `useful`, `superseded`, `wrong_worktree`, `contradicts_policy`, or `unknown`.
    pub classification: &'static str,
    /// Whether a caller-requested detail read is available.
    pub detail_available: bool,
}
