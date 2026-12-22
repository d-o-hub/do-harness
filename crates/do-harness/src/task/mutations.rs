//! Task lifecycle commands: add, advance, done, fail, and remove.
//!
//! Split out of `task.rs` so neither file approaches the 500-line ceiling, and
//! because these are the only task operations that write workflow events.

use std::path::Path;

use anyhow::{Context, Result};
use do_harness_types::{Beat, TaskState, WorkflowEvent};

/// Validates a `remove` without mutating: the task exists and has no event
/// trail to destroy.
async fn remove_gate(root: &Path, id: i64) -> Result<do_harness_db::Connection> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    if do_harness_db::get_task(&conn, id).await?.is_none() {
        anyhow::bail!("task {id} not found");
    }
    let mut rows = conn
        .query(
            "SELECT COUNT(*) FROM workflow_events WHERE task_id = ?",
            [id],
        )
        .await?;
    let events: i64 = match rows.next().await? {
        Some(row) => row.get(0)?,
        None => 0,
    };
    if events > 0 {
        anyhow::bail!(
            "task {id} has {events} workflow event(s) and cannot be removed: the event log is \
             append-only, so deleting it would destroy audit evidence. Use `task fail {id}` to \
             close it with a recorded transition, or `task done {id}` once its sensor gates pass."
        );
    }
    Ok(conn)
}

/// Previews a `remove` for `--dry-run`: the same gate, no writes.
///
/// # Errors
///
/// Returns the same refusals [`remove_task`] would produce.
pub async fn preview_remove(root: &Path, id: i64) -> Result<()> {
    remove_gate(root, id).await.map(|_| ())
}

/// Removes a task from the state database.
///
/// A task that has an event trail cannot be deleted: `workflow_events` is
/// append-only and hash-chained, so removing its rows would destroy audit
/// evidence and break the chain (`audit-chain`) for every later event. Deleting
/// only the `tasks` row is impossible for the same reason — the
/// `workflow_events.task_id` foreign key has no cascade, which is what the raw
/// `FOREIGN KEY constraint failed` error used to surface.
///
/// Every task created through `task add` writes a `TaskAdded` event, so in
/// practice `remove` only deletes orphan rows (the out-of-band case `doctor`
/// already flags). For a real task the supported transition is `task fail`,
/// which appends `TaskFailed { id }` — a terminal transition that leaves the
/// audit trail intact, though it records no actor or reason. A first-class
/// "cancelled" state is not modelled: adding one means a new `WorkflowEvent`
/// variant, a new `TaskState`, and a projection change, so it is deliberately
/// not faked here.
pub async fn remove_task(root: &Path, id: i64) -> Result<()> {
    let conn = remove_gate(root, id).await?;
    let deleted = conn.execute("DELETE FROM tasks WHERE id = ?", [id]).await?;
    if deleted == 0 {
        anyhow::bail!("task {id} not found");
    }
    println!("Removed orphan task {id} (no event trail)");
    Ok(())
}

/// Method, title, and parent validation shared by `add` and its `--dry-run`
/// twin. Returns the loaded method catalog so the caller evaluates the `add`
/// guard against the same policy it validated.
async fn validate_new_task(
    root: &Path,
    title: &str,
    method: Option<&str>,
    parent_id: Option<i64>,
    conn: Option<&do_harness_db::Connection>,
) -> Result<Vec<do_harness_types::Method>> {
    if title.trim().is_empty() {
        anyhow::bail!("task title cannot be empty");
    }
    let methods = crate::methods::load_methods(root).await?;
    if let Some(method_name) = method {
        if crate::methods::find_method(&methods, method_name).is_none() {
            anyhow::bail!("unknown method '{method_name}': not in plans/methods.json");
        }
    }
    if let Some(parent) = parent_id {
        let exists = match conn {
            Some(conn) => do_harness_db::get_task(conn, parent).await?.is_some(),
            // A preview never migrates or opens a writer: the read-only handle
            // proves the parent exists without creating the database as a side
            // effect of a dry run.
            None => match do_harness_db::connect_read_only(do_harness_db::db_path(root)).await {
                Ok(conn) => do_harness_db::get_task(&conn, parent).await?.is_some(),
                Err(_) => false,
            },
        };
        if !exists {
            anyhow::bail!("parent task {parent} not found");
        }
    }
    Ok(methods)
}

/// Previews an `add` for `--dry-run`: the same gate, no migration and no write.
///
/// The `add` guard is evaluated here exactly as the real path evaluates it, so a
/// dry run cannot report success for a task the insert would refuse.
///
/// # Errors
///
/// Returns the same refusals [`add_task`] would produce.
pub async fn preview_add(
    root: &Path,
    title: &str,
    method: Option<&str>,
    parent_id: Option<i64>,
) -> Result<()> {
    let methods = validate_new_task(root, title, method, parent_id, None).await?;
    let cfg = crate::config::load(root, None).await?;
    super::guards::evaluate_add(root, method, &methods, &cfg)?;
    Ok(())
}

/// Inserts a new task in `pending` state with `subtask_index = 0`.
///
/// The `add` guard is evaluated before the write and again inside the insert
/// transaction: the transaction's two observations must agree, so a policy or
/// `contract_version` edit that lands mid-write fails closed instead of storing a
/// task whose guard never held.
pub async fn add_task(
    root: &Path,
    title: &str,
    method: Option<&str>,
    parent_id: Option<i64>,
    precondition: Option<&str>,
) -> Result<(i64, WorkflowEvent)> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let methods = validate_new_task(root, title, method, parent_id, Some(&conn)).await?;
    let cfg = crate::config::load(root, None).await?;
    super::guards::evaluate_add(root, method, &methods, &cfg)?;
    do_harness_db::insert_task_with_guard_snapshot(
        &conn,
        &do_harness_db::NewTask {
            title,
            method,
            subtask_index: 0,
            precondition,
            parent_id,
        },
        || {
            let methods = crate::methods::load_methods_sync(root).map_err(|err| {
                do_harness_db::DbError::Invariant(format!(
                    "cannot establish current method policy: {err}"
                ))
            })?;
            let cfg = crate::config::load_sync(root).map_err(|err| {
                do_harness_db::DbError::Invariant(format!("cannot establish current config: {err}"))
            })?;
            // Advisory rows were already reported by the pre-check; this call
            // re-observes and re-enforces inside the transaction.
            let facts = super::guards::add_facts(root, method, &methods, &cfg)
                .map_err(|err| do_harness_db::DbError::Invariant(format!("{err:#}")))?;
            super::guards::ensure_add_allowed(&facts)
                .map_err(|err| do_harness_db::DbError::Invariant(format!("{err:#}")))?;
            Ok(facts)
        },
    )
    .await
    .map_err(anyhow::Error::from)
}

/// Validated state for an `advance` transition: the open connection plus the
/// current subtask's name and sensor.
struct AdvanceGate {
    task: do_harness_types::TaskRecord,
    conn: do_harness_db::Connection,
    sensor: Option<String>,
    subtask_name: String,
    claim_token: Option<String>,
}

/// Validates an `advance` without mutating.
async fn advance_gate(root: &Path, id: i64, claim_token: Option<&str>) -> Result<AdvanceGate> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let task = do_harness_db::get_task(&conn, id)
        .await?
        .with_context(|| format!("task {id} not found"))?;
    if matches!(task.status, TaskState::Done | TaskState::Failed) {
        anyhow::bail!("task {id} is {}; cannot advance", task.status.as_str());
    }
    let Some(method_name) = task.method.as_deref() else {
        anyhow::bail!("task {id} has no method; cannot advance");
    };
    let idx = usize::try_from(task.subtask_index)
        .with_context(|| format!("task {id} has an invalid subtask_index"))?;
    let methods = crate::methods::load_methods(root).await?;
    let method = crate::methods::find_method(&methods, method_name)
        .with_context(|| format!("task {id} references unknown method '{method_name}'"))?;
    if idx >= method.subtasks.len() {
        anyhow::bail!("task {id} has no more subtasks to advance");
    }
    if let Some(sensor) = &method.subtasks[idx].sensor {
        let beats = do_harness_db::list_beats(&conn, Some(id)).await?;
        if !latest_sensor_beat_ok(&beats, sensor) {
            anyhow::bail!(
                "cannot advance task {id}: subtask '{}' requires sensor '{sensor}' to pass (run: do-harness verify --record --task {id})",
                method.subtasks[idx].name
            );
        }
    }
    let claim_token = super::coordination::transition_claim_token(&conn, id, claim_token).await?;
    Ok(AdvanceGate {
        task,
        conn,
        sensor: method.subtasks[idx].sensor.clone(),
        subtask_name: method.subtasks[idx].name.clone(),
        claim_token,
    })
}

/// Previews an `advance` for `--dry-run`: the same gate, no writes.
///
/// # Errors
///
/// Returns the same refusals [`advance_task`] would produce.
pub async fn preview_advance(root: &Path, id: i64) -> Result<()> {
    let gate = advance_gate(root, id, None).await?;
    let sensors: Vec<String> = gate.sensor.iter().cloned().collect();
    super::freshness::preview(root, &gate.conn, &gate.task, &sensors, false).await
}

/// Advances the subtask pointer of a task.
///
/// A task with an active claim must present its fencing token: the claim is
/// rechecked inside the transition transaction, so a worker whose claim was
/// recovered and reclaimed cannot advance a newer claim.
pub async fn advance_task(
    root: &Path,
    id: i64,
    claim_token: Option<&str>,
) -> Result<(i64, WorkflowEvent)> {
    let gate = advance_gate(root, id, claim_token).await?;
    let sensors: Vec<String> = gate.sensor.iter().cloned().collect();
    do_harness_db::transition_with_coordination_guards(
        &gate.conn,
        id,
        do_harness_db::FreshTransition::Advance,
        gate.claim_token.as_deref(),
        None,
        || super::freshness::snapshot(root, &gate.task, &sensors, false),
    )
    .await
    .map(|(index, event, decisions)| {
        super::guards::print_advisory(&decisions);
        (index, event)
    })
    .map_err(|err| match err {
        do_harness_db::DbError::GateUnsatisfied { sensor, .. } => anyhow::anyhow!(
            "cannot advance task {id}: subtask '{}' requires sensor '{sensor}' to pass (run: do-harness verify --record --task {id})",
            gate.subtask_name
        ),
        do_harness_db::DbError::CoordinationGate { task_id, reason } => anyhow::anyhow!(
            "cannot advance task {task_id}: coordination gate failed ({reason})"
        ),
        other => other.into(),
    })
}

fn latest_sensor_beat_ok(beats: &[Beat], sensor: &str) -> bool {
    beats
        .iter()
        .rev()
        .find(|beat| beat.is_sensor_beat_for(sensor))
        .is_some_and(Beat::is_ok)
}

/// Validated state for a `done` transition.
struct DoneGate {
    task: do_harness_types::TaskRecord,
    conn: do_harness_db::Connection,
    required_sensors: Vec<String>,
    claim_token: Option<String>,
}

/// Validates a `done` transition without mutating.
async fn done_gate(root: &Path, id: i64, claim_token: Option<&str>) -> Result<DoneGate> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let task = do_harness_db::get_task(&conn, id)
        .await?
        .with_context(|| format!("task {id} not found"))?;
    if matches!(task.status, TaskState::Done | TaskState::Failed) {
        anyhow::bail!("task {id} is {}; cannot mark done", task.status.as_str());
    }
    let claim_token = super::coordination::transition_claim_token(&conn, id, claim_token).await?;
    let Some(method_name) = task.method.as_deref() else {
        return Ok(DoneGate {
            task,
            conn,
            required_sensors: Vec::new(),
            claim_token,
        });
    };
    let methods = crate::methods::load_methods(root).await?;
    let method = crate::methods::find_method(&methods, method_name)
        .with_context(|| format!("task {id} references unknown method '{method_name}'"))?;
    let index = usize::try_from(task.subtask_index)
        .with_context(|| format!("task {id} has an invalid subtask_index"))?;
    let last_sensor = method.subtasks.iter().rposition(|sub| sub.sensor.is_some());
    let past_all_sensor_gates =
        index >= method.subtasks.len() || last_sensor.is_some_and(|last| index > last);
    if !past_all_sensor_gates {
        anyhow::bail!(
            "task {id} is not done: subtasks remain (subtask_index {} of {})",
            task.subtask_index,
            method.subtasks.len()
        );
    }
    let required_sensors: Vec<String> = method
        .subtasks
        .iter()
        .take(index.min(method.subtasks.len()))
        .filter_map(|sub| sub.sensor.clone())
        .collect();
    Ok(DoneGate {
        task,
        conn,
        required_sensors,
        claim_token,
    })
}

/// Previews a `done` transition for `--dry-run`: the same gate, no writes.
///
/// # Errors
///
/// Returns the same refusals [`done_task`] would produce.
pub async fn preview_done(root: &Path, id: i64) -> Result<()> {
    let gate = done_gate(root, id, None).await?;
    super::freshness::preview(root, &gate.conn, &gate.task, &gate.required_sensors, true).await
}

/// Marks a task as done once all sensor-gated subtasks have passed.
///
/// A claimed task must present its fencing token, and a task with
/// barrier-flagged dependencies must carry an integration barrier receipt
/// that is fresh for the current integration revision and strict policy —
/// both rechecked inside the transition transaction, so a superseded claim or
/// stale combined evidence cannot complete the task.
pub async fn done_task(root: &Path, id: i64, claim_token: Option<&str>) -> Result<WorkflowEvent> {
    let gate = done_gate(root, id, claim_token).await?;
    let env = super::coordination::barrier_env(root, None)?;
    do_harness_db::transition_with_coordination_guards(
        &gate.conn,
        id,
        do_harness_db::FreshTransition::Complete,
        gate.claim_token.as_deref(),
        Some(&env),
        || super::freshness::snapshot(root, &gate.task, &gate.required_sensors, true),
    )
    .await
    .map(|(_, event, decisions)| {
        super::guards::print_advisory(&decisions);
        event
    })
    .map_err(|err| match err {
        do_harness_db::DbError::GateUnsatisfied { sensor, .. } => anyhow::anyhow!(
            "cannot mark task {id} done: sensor '{sensor}' has no fresh passing beat (run: do-harness verify --record --task {id})"
        ),
        do_harness_db::DbError::CoordinationGate { task_id, reason } => anyhow::anyhow!(
            "cannot mark task {task_id} done: coordination gate failed ({reason}); re-verify the \
             combined predecessor work in the integration checkout and record a fresh barrier \
             receipt (do-harness task barrier)"
        ),
        other => other.into(),
    })
}

/// Validates a `fail` transition without mutating.
async fn fail_gate(root: &Path, id: i64) -> Result<do_harness_db::Connection> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    if do_harness_db::get_task(&conn, id).await?.is_none() {
        anyhow::bail!("task {id} not found");
    }
    Ok(conn)
}

/// Previews a `fail` transition for `--dry-run`: the same gate, no writes.
///
/// # Errors
///
/// Returns the same refusals [`fail_task`] would produce.
pub async fn preview_fail(root: &Path, id: i64) -> Result<()> {
    fail_gate(root, id).await.map(|_| ())
}

/// Marks a task as failed.
pub async fn fail_task(root: &Path, id: i64) -> Result<WorkflowEvent> {
    let conn = fail_gate(root, id).await?;
    do_harness_db::update_task_status_with_event(&conn, id, TaskState::Failed, &[])
        .await
        .map_err(anyhow::Error::from)
}
