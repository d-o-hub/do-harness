//! Read-only deterministic readiness projection (#753 item 2).

use do_harness_types::{ReadinessBlocker, TaskReadiness, TaskState};
use libsql::Connection;

use crate::error::Result;

use super::barrier::barrier_blockers;
use super::claims::active_claim;
use super::deps::direct_predecessors;

/// The environment an integration barrier receipt is rechecked against: the
/// revision of the designated integration checkout and the fingerprint of the
/// configured strict signal policy. Both are supplied by the caller (the CLI
/// derives them), never read from untrusted state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrierEnv {
    /// Integrated revision the evidence must be bound to, when the caller
    /// could determine it; `None` fails the barrier closed.
    pub revision: Option<String>,
    /// Fingerprint of the strict signal policy the verification used.
    pub policy_fingerprint: String,
}

/// Computes the deterministic readiness projection for one task.
///
/// The projection is read-only and stable: blockers are reported in a fixed
/// order (claim, lifecycle, dependencies in ascending id, barrier) so
/// identical inputs produce identical output. A task is ready when it
/// exists, is not terminal, is not actively claimed, has no open or failed
/// predecessor, and — when it has barrier-flagged dependencies — has a
/// barrier receipt that is fresh for the supplied environment.
///
/// # Errors
///
/// Returns an error only when a read fails; refusals are data, not errors.
pub async fn task_readiness(
    conn: &Connection,
    task_id: i64,
    barrier_env: Option<&BarrierEnv>,
) -> Result<TaskReadiness> {
    let mut blockers = Vec::new();
    let Some(task) = crate::get_task(conn, task_id).await? else {
        return Ok(TaskReadiness {
            task_id,
            ready: false,
            blockers: vec![ReadinessBlocker {
                code: "missing_task".into(),
                detail: format!("task {task_id} does not exist"),
            }],
        });
    };
    if let Some(claim) = active_claim(conn, task_id).await? {
        blockers.push(ReadinessBlocker {
            code: "claimed".into(),
            detail: format!("claimed by {} (fence {})", claim.owner, claim.fence),
        });
    }
    if matches!(task.status, TaskState::Done | TaskState::Failed) {
        blockers.push(ReadinessBlocker {
            code: "terminal".into(),
            detail: format!("task is {}", task.status.as_str()),
        });
    }
    for edge in direct_predecessors(conn, task_id).await? {
        let Some(predecessor) = crate::get_task(conn, edge.depends_on).await? else {
            blockers.push(ReadinessBlocker {
                code: "dependency_missing".into(),
                detail: format!("predecessor {} does not exist", edge.depends_on),
            });
            continue;
        };
        match predecessor.status {
            TaskState::Done => {}
            TaskState::Failed => blockers.push(ReadinessBlocker {
                code: "dependency_failed".into(),
                detail: format!("predecessor {} failed", edge.depends_on),
            }),
            _ => blockers.push(ReadinessBlocker {
                code: "dependency_open".into(),
                detail: format!(
                    "predecessor {} is {}",
                    edge.depends_on,
                    predecessor.status.as_str()
                ),
            }),
        }
    }
    blockers.extend(barrier_blockers(conn, task_id, barrier_env).await?);
    let ready = blockers.is_empty();
    Ok(TaskReadiness {
        task_id,
        ready,
        blockers,
    })
}
