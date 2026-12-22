//! Task transitions that consume fresh input identities within the write transaction.
use do_harness_types::{TaskAdvanced, TaskCompleted, TaskState, WorkflowEvent};
use libsql::Connection;

use super::guards::{TaskGuardDecision, TaskGuardInput, check_task_guards};
use crate::{DbError, Result};

/// Prefix for an observed identity that must never authorize cached reuse.
pub const OBSERVATION_ONLY_PREFIX: &str = "observed:";
const BUSY_RETRIES: usize = 3;

/// A transition with a freshness gate. Failing a task needs no passing evidence.
#[derive(Clone, Copy)]
pub enum FreshTransition {
    /// Advance a nonterminal task's next subtask.
    Advance,
    /// Complete a nonterminal task.
    Complete,
}

/// Check canonical current inputs and latest named beats in the same immediate
/// transaction as the task/event update. `snapshot` is evaluated twice inside
/// the transaction; it must return the method/index and required sensor identities.
/// External worktree writes are not `SQLite` transactions: observed drift fails
/// closed, but callers must prevent hostile concurrent filesystem mutation.
///
/// # Errors
/// Returns an error for stale/missing evidence, drift, a concurrent task change,
/// an invalid transition, or a database failure. A failed check rolls back.
pub async fn transition_with_freshness<F>(
    conn: &Connection,
    id: i64,
    transition: FreshTransition,
    snapshot: F,
) -> Result<(i64, WorkflowEvent)>
where
    F: Fn() -> Result<FreshTaskInputs>,
{
    transition_with_guards(conn, id, transition, || Ok((snapshot()?, Vec::new())))
        .await
        .map(|(index, event, _)| (index, event))
}

/// Check optional guards inside the same transaction as the existing gates.
///
/// # Errors
/// Returns an error when guard evaluation, freshness validation, or the task
/// mutation fails. The task and its event are rolled back together.
pub async fn transition_with_guards<F>(
    conn: &Connection,
    id: i64,
    transition: FreshTransition,
    snapshot: F,
) -> Result<(i64, WorkflowEvent, Vec<TaskGuardDecision>)>
where
    F: Fn() -> Result<(FreshTaskInputs, Vec<TaskGuardInput>)>,
{
    gated_transition(conn, id, transition, None, snapshot).await
}

/// The shared transition body. `coord` carries the optional coordination
/// gates (#753): the fencing token a claimed task must present, and the
/// integration barrier environment a completion must satisfy. `None` keeps
/// the legacy ungated behavior exactly.
pub(crate) async fn gated_transition<F>(
    conn: &Connection,
    id: i64,
    transition: FreshTransition,
    coord: Option<(
        Option<&str>,
        Option<&crate::repo_coordination::readiness::BarrierEnv>,
    )>,
    snapshot: F,
) -> Result<(i64, WorkflowEvent, Vec<TaskGuardDecision>)>
where
    F: Fn() -> Result<(FreshTaskInputs, Vec<TaskGuardInput>)>,
{
    crate::retry_on_busy(BUSY_RETRIES, || async {
        let tx = crate::tx::begin_immediate(conn).await?;
        let before = snapshot()?;
        let (inputs, guards) = &before;
        let task = crate::get_task(&tx, id)
            .await?
            .ok_or_else(|| DbError::NotFound(format!("task {id} not found")))?;
        if task.method != inputs.method || task.subtask_index != inputs.subtask_index {
            return Err(DbError::InvalidTaskTransition(
                "task changed during validation".into(),
            ));
        }
        if let Some((claim_token, barrier_env)) = coord {
            crate::repo_coordination::claims::ensure_claim_authorized_on(&tx, id, claim_token)
                .await?;
            if matches!(transition, FreshTransition::Complete) {
                crate::repo_coordination::barrier::ensure_barrier_satisfied_on(
                    &tx,
                    id,
                    barrier_env,
                )
                .await?;
            }
        }
        let decisions = check_task_guards(&tx, id, guards).await?;
        for (sensor, digest) in &inputs.sensors {
            let beat = crate::latest_sensor_beat(&tx, sensor, &format!("task:{id}")).await?;
            if !beat.is_some_and(|b| {
                b.status.is_ok()
                    && b.exit_code == Some(0)
                    && b.input_digest.as_deref().is_some_and(|stored| {
                        stored
                            .strip_prefix(OBSERVATION_ONLY_PREFIX)
                            .unwrap_or(stored)
                            == digest
                    })
            }) {
                return Err(DbError::GateUnsatisfied {
                    task_id: id,
                    sensor: sensor.clone(),
                });
            }
        }
        let (index, event) = match transition {
            FreshTransition::Advance => {
                let index = crate::repo::advance_subtask(&tx, id).await?;
                (
                    index,
                    WorkflowEvent::TaskAdvanced(TaskAdvanced {
                        id,
                        subtask_index: index,
                    }),
                )
            }
            FreshTransition::Complete => {
                crate::repo::update_task_status(&tx, id, TaskState::Done).await?;
                // Completing the task releases its active claim in the same
                // transaction: a terminal task has nothing left to reserve.
                tx.execute(
                    "UPDATE task_claims SET released_at = ?2 \
                     WHERE task_id = ?1 AND released_at IS NULL",
                    libsql::params!(id, crate::migrate::unix_now()),
                )
                .await?;
                (
                    task.subtask_index,
                    WorkflowEvent::TaskCompleted(TaskCompleted { id }),
                )
            }
        };
        super::append_event_on(&tx, id, &event).await?;
        if before != snapshot()? {
            return Err(DbError::Invariant(
                "verification inputs changed during task transition".into(),
            ));
        }
        tx.commit().await?;
        Ok((index, event, decisions))
    })
    .await
}

/// Safe current identities and the task version used to select its method gates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshTaskInputs {
    /// Expected method name.
    pub method: Option<String>,
    /// Expected current subtask index.
    pub subtask_index: i64,
    /// Policy identity rechecked even for transitions without named sensors.
    pub policy_fingerprint: String,
    /// Named sensors and canonical digests (no raw input values).
    pub sensors: Vec<(String, String)>,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use std::cell::Cell;

    #[tokio::test(flavor = "current_thread")]
    async fn a_snapshot_race_rolls_back_the_task_and_event_together() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
        let (id, _) = crate::insert_task_with_event(
            &conn,
            &crate::NewTask {
                title: "race",
                method: None,
                subtask_index: 0,
                precondition: None,
                parent_id: None,
            },
        )
        .await
        .unwrap();
        let calls = Cell::new(0);
        let result = transition_with_freshness(&conn, id, FreshTransition::Complete, || {
            calls.set(calls.get() + 1);
            Ok(FreshTaskInputs {
                method: None,
                policy_fingerprint: "policy".into(),
                subtask_index: i64::from(calls.get() > 1),
                sensors: Vec::new(),
            })
        })
        .await;
        assert!(result.is_err());
        assert_eq!(
            crate::get_task(&conn, id).await.unwrap().unwrap().status,
            TaskState::Pending
        );
        assert_eq!(crate::list_all_events(&conn).await.unwrap().len(), 1);
    }

    fn new_task(title: &str) -> crate::NewTask<'_> {
        crate::NewTask {
            title,
            method: None,
            subtask_index: 0,
            precondition: None,
            parent_id: None,
        }
    }

    /// A guard fact that changes across the insert is a race, not a pass: the
    /// task, its event, and the policy identity are written together or not at
    /// all.
    #[tokio::test(flavor = "current_thread")]
    async fn a_guard_fact_change_rolls_back_the_insert() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
        let observations = Cell::new(0);
        let result = crate::insert_task_with_guard_snapshot(&conn, &new_task("drift"), || {
            observations.set(observations.get() + 1);
            Ok(observations.get())
        })
        .await;
        assert!(
            result.is_err(),
            "a changed guard fact must refuse the insert"
        );
        assert_eq!(observations.get(), 2, "both observations are taken");
        assert_eq!(crate::list_tasks(&conn).await.unwrap(), Vec::new());
        assert_eq!(crate::list_all_events(&conn).await.unwrap(), Vec::new());
    }

    /// A snapshot that refuses on its first observation writes nothing at all:
    /// the refusal happens inside the transaction, before the row.
    #[tokio::test(flavor = "current_thread")]
    async fn a_refused_guard_snapshot_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
        let result = crate::insert_task_with_guard_snapshot(&conn, &new_task("refused"), || {
            Err::<(), _>(DbError::Invariant("guard refused".into()))
        })
        .await;
        assert!(result.is_err());
        assert_eq!(crate::list_tasks(&conn).await.unwrap(), Vec::new());
        assert_eq!(crate::list_all_events(&conn).await.unwrap(), Vec::new());
    }

    /// The ungated insert still stores a task and its event, so the wrapper
    /// cannot make every write depend on a guard.
    #[tokio::test(flavor = "current_thread")]
    async fn an_ungated_insert_still_writes_the_task_and_its_event() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::connect_and_migrate(dir.path()).await.unwrap();
        let (id, event) = crate::insert_task_with_event(&conn, &new_task("plain"))
            .await
            .unwrap();
        assert_eq!(id, 1);
        assert!(matches!(event, WorkflowEvent::TaskAdded(_)));
        assert_eq!(crate::list_all_events(&conn).await.unwrap().len(), 1);
    }
}
