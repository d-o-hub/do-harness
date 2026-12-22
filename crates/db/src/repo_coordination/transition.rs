//! Task transitions with the coordination gates applied inside the write
//! transaction (#753): claim authorization on advance/completion and the
//! integration barrier recheck on completion.

use crate::Result;
use do_harness_types::WorkflowEvent;
use libsql::Connection;

use crate::repo_coordination::readiness::BarrierEnv;
use crate::repo_workflow::{FreshTaskInputs, FreshTransition, TaskGuardDecision, TaskGuardInput};

/// [`crate::repo_workflow::transition_with_guards`] plus the in-transaction
/// coordination gates:
///
/// - a task with an active claim may only transition with the matching
///   fencing token, so a superseded (recovered-then-reclaimed) worker cannot
///   advance or complete a newer claim;
/// - a completion of a task with barrier-flagged dependencies must carry a
///   barrier receipt that is fresh for the supplied environment, so an old
///   completed record is never conflated with new integration evidence.
///
/// Tasks without claims and without barrier dependencies keep the exact
/// legacy behavior of the ungated transition.
///
/// # Errors
///
/// Returns the same errors as the ungated transition, plus a typed
/// [`crate::DbError::CoordinationGate`] when a claim or barrier gate fails.
/// A failed gate rolls the task, its event, and the claim state back
/// together.
pub async fn transition_with_coordination_guards<F>(
    conn: &Connection,
    id: i64,
    transition: FreshTransition,
    claim_token: Option<&str>,
    barrier_env: Option<&BarrierEnv>,
    snapshot: F,
) -> Result<(i64, WorkflowEvent, Vec<TaskGuardDecision>)>
where
    F: Fn() -> Result<(FreshTaskInputs, Vec<TaskGuardInput>)>,
{
    crate::repo_workflow::gated_transition(
        conn,
        id,
        transition,
        Some((claim_token, barrier_env)),
        snapshot,
    )
    .await
}
