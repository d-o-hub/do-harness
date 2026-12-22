//! Local coordination repository: dependency edges, fenced claims, readiness,
//! and integration barrier receipts (#753).
//!
//! All coordination state lives in the additive tables from migration 0025
//! and is written inside `BEGIN IMMEDIATE` transactions, exactly like the
//! workflow command writers. The published [`do_harness_types::TaskRecord`]
//! and [`do_harness_types::WorkflowEvent`] contracts are untouched: the
//! `workflow_events` payload must always deserialize as the published enum,
//! so coordination facts get their own tables instead of new event kinds.

pub(crate) mod barrier;
pub mod claims;
pub mod deps;
pub(crate) mod readiness;
mod transition;

pub use barrier::{barrier_input_fingerprint, list_barrier_receipts, record_barrier};
pub use claims::{
    active_claim, claim_task, list_claims, mint_claim_token, recover_claim, release_task,
};
pub use deps::{add_dependency, list_dependencies, remove_dependency};
pub use readiness::{BarrierEnv, task_readiness};
pub use transition::transition_with_coordination_guards;

#[cfg(test)]
mod tests;
