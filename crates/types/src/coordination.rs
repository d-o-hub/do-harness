//! Opt-in local coordination contracts for parallel coding agents (#753).
//!
//! These are additive read models for the coordination tables introduced by
//! migration 0025. They deliberately do not extend [`crate::task::TaskRecord`]
//! or the published [`crate::workflow::WorkflowEvent`] vocabulary: workers
//! coordinate through separate versioned records, so legacy uncoordinated
//! flows keep their exact wire contracts.

use serde::{Deserialize, Serialize};

/// One directed dependency edge: `task_id` must not start before `depends_on`
/// is done. A parent relationship is not an execution dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskDependencyEdge {
    /// Task gated by the edge.
    pub task_id: i64,
    /// Predecessor that must be `done` first.
    pub depends_on: i64,
    /// Whether this edge requires an integration barrier receipt: the
    /// combined predecessor changes must be verified in the designated
    /// integration checkout before this task may start.
    pub barrier: bool,
    /// Unix timestamp the edge was recorded.
    pub created_at: i64,
}

/// One accepted revision of a predecessor, bound into a barrier receipt.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarrierPredecessor {
    /// Predecessor task id.
    pub task_id: i64,
    /// Revision the predecessor's change was accepted at.
    pub revision: String,
}

/// Integration barrier receipt: proof that the combined predecessor changes
/// were verified in the designated integration checkout by the configured
/// strict signal set. No individual worker's green result is sufficient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarrierReceipt {
    /// Task the receipt gates.
    pub task_id: i64,
    /// Exact integrated revision the verification ran against.
    pub revision: String,
    /// Fingerprint of the strict signal policy the verification used.
    pub policy_fingerprint: String,
    /// Fingerprint over the integrated revision, policy, and predecessor
    /// identities with their accepted revisions.
    pub input_fingerprint: String,
    /// Predecessor identities and accepted revisions, sorted by task id.
    pub predecessors: Vec<BarrierPredecessor>,
    /// Unix timestamp the receipt was recorded.
    pub verified_at: i64,
}

/// The active (or, after release, last) claim state of one task.
///
/// A claim is coordination, not security authorization: the token is an
/// opaque fencing handle, and `fence` increases monotonically with every
/// claim so a stale worker cannot release or complete a newer claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskClaimRecord {
    /// Claimed task id.
    pub task_id: i64,
    /// Opaque worker identity supplied at claim time.
    pub owner: String,
    /// Opaque fencing token bound to the current fence.
    pub claim_token: String,
    /// Monotonically increasing fencing generation.
    pub fence: i64,
    /// Optional declared write scope (a path-pattern hint).
    pub write_scope: Option<String>,
    /// Unix timestamp the claim was made.
    pub claimed_at: i64,
    /// Unix timestamp the claim was released, when it was.
    pub released_at: Option<i64>,
}

/// Why a task is not ready to be claimed or started. Stable machine-readable
/// codes; `detail` is for humans and never parsed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadinessBlocker {
    /// One of `claimed`, `terminal`, `dependency_open`, `dependency_failed`,
    /// `barrier_missing`, `barrier_stale`, `barrier_mismatch`, or
    /// `barrier_revision_unknown`.
    pub code: String,
    /// Human-readable explanation.
    pub detail: String,
}

/// Deterministic readiness projection for one task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskReadiness {
    /// Task id the projection describes.
    pub task_id: i64,
    /// Whether the task may be claimed and started now.
    pub ready: bool,
    /// Blockers, in a stable order (claim, lifecycle, dependencies, barrier).
    pub blockers: Vec<ReadinessBlocker>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unknown fields are rejected so stale payloads fail loudly.
    #[test]
    fn coordination_records_reject_unknown_fields() {
        let bad = r#"{"task_id": 1, "depends_on": 2, "created_at": 1, "bogus": true}"#;
        assert!(serde_json::from_str::<TaskDependencyEdge>(bad).is_err());
        let bad = r#"{"task_id": 1, "owner": "w", "claim_token": "t", "fence": 1,
            "claimed_at": 1, "released_at": null, "bogus": true}"#;
        assert!(serde_json::from_str::<TaskClaimRecord>(bad).is_err());
    }
}
