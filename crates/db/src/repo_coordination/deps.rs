//! Directed dependency edges with cycle and post-claim edit rejection.

use crate::error::{DbError, Result};
use crate::migrate::unix_now;
use crate::tx::begin_immediate;
use do_harness_types::TaskDependencyEdge;
use libsql::{Connection, params, params::Params};

/// Loads every dependency edge in stable `(task_id, depends_on)` order.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_dependencies(conn: &Connection) -> Result<Vec<TaskDependencyEdge>> {
    let mut rows = conn
        .query(
            "SELECT task_id, depends_on, barrier, created_at FROM task_dependencies \
             ORDER BY task_id, depends_on",
            Params::None,
        )
        .await?;
    let mut edges = Vec::new();
    while let Some(row) = rows.next().await? {
        edges.push(TaskDependencyEdge {
            task_id: row.get(0)?,
            depends_on: row.get(1)?,
            barrier: row.get::<i64>(2)? != 0,
            created_at: row.get(3)?,
        });
    }
    Ok(edges)
}

/// Adds the edge `task_id -> depends_on` in one immediate transaction.
///
/// Refuses self edges, missing tasks, duplicate edges, edges that would
/// create a cycle, and any edit that touches a task with an active claim:
/// changing a claimed task's readiness after reservation is unsafe by
/// definition (#753 item 1).
///
/// # Errors
///
/// Returns a typed [`DbError::CoordinationRefused`] for every refusal above,
/// or a database failure. Nothing is committed on refusal.
pub async fn add_dependency(
    conn: &Connection,
    task_id: i64,
    depends_on: i64,
    barrier: bool,
) -> Result<TaskDependencyEdge> {
    crate::retry_on_busy(3, || async {
        let tx = begin_immediate(conn).await?;
        let edge = add_dependency_on(&tx, task_id, depends_on, barrier).await?;
        tx.commit().await?;
        Ok(edge)
    })
    .await
}

/// Transaction body for [`add_dependency`].
pub(crate) async fn add_dependency_on(
    conn: &Connection,
    task_id: i64,
    depends_on: i64,
    barrier: bool,
) -> Result<TaskDependencyEdge> {
    if task_id == depends_on {
        return Err(DbError::CoordinationRefused(format!(
            "task {task_id} cannot depend on itself"
        )));
    }
    for id in [task_id, depends_on] {
        if crate::get_task(conn, id).await?.is_none() {
            return Err(DbError::CoordinationRefused(format!(
                "task {id} does not exist"
            )));
        }
        if super::claims::active_claim(conn, id).await?.is_some() {
            return Err(DbError::CoordinationRefused(format!(
                "task {id} has an active claim; dependency edits after a claim are refused"
            )));
        }
    }
    if edge_exists(conn, task_id, depends_on).await? {
        return Err(DbError::CoordinationRefused(format!(
            "edge {task_id} -> {depends_on} already exists"
        )));
    }
    if reaches(conn, depends_on, task_id).await? {
        return Err(DbError::CoordinationRefused(format!(
            "edge {task_id} -> {depends_on} would create a dependency cycle"
        )));
    }
    let created_at = unix_now();
    conn.execute(
        "INSERT INTO task_dependencies (task_id, depends_on, barrier, created_at) \
         VALUES (?1, ?2, ?3, ?4)",
        params!(task_id, depends_on, i64::from(barrier), created_at),
    )
    .await?;
    Ok(TaskDependencyEdge {
        task_id,
        depends_on,
        barrier,
        created_at,
    })
}

/// Removes the edge `task_id -> depends_on`; refuses edits that touch a task
/// with an active claim, and reports a missing edge as not found.
///
/// # Errors
///
/// Returns a typed refusal, a [`DbError::NotFound`] for a missing edge, or a
/// database failure.
pub async fn remove_dependency(conn: &Connection, task_id: i64, depends_on: i64) -> Result<()> {
    crate::retry_on_busy(3, || async {
        let tx = begin_immediate(conn).await?;
        for id in [task_id, depends_on] {
            if super::claims::active_claim(&tx, id).await?.is_some() {
                return Err(DbError::CoordinationRefused(format!(
                    "task {id} has an active claim; dependency edits after a claim are refused"
                )));
            }
        }
        let removed = tx
            .execute(
                "DELETE FROM task_dependencies WHERE task_id = ?1 AND depends_on = ?2",
                params!(task_id, depends_on),
            )
            .await?;
        if removed == 0 {
            return Err(DbError::NotFound(format!(
                "edge {task_id} -> {depends_on} does not exist"
            )));
        }
        tx.commit().await?;
        Ok(())
    })
    .await
}

/// Whether the edge already exists.
async fn edge_exists(conn: &Connection, task_id: i64, depends_on: i64) -> Result<bool> {
    let mut rows = conn
        .query(
            "SELECT 1 FROM task_dependencies WHERE task_id = ?1 AND depends_on = ?2",
            params!(task_id, depends_on),
        )
        .await?;
    Ok(rows.next().await?.is_some())
}

/// Depth-first reachability: is `target` reachable from `start` by following
/// `task_id -> depends_on` edges? Runs on a transaction connection so the
/// cycle check and the insert commit or roll back together.
async fn reaches(conn: &Connection, start: i64, target: i64) -> Result<bool> {
    let mut visited = std::collections::BTreeSet::new();
    let mut stack = vec![start];
    while let Some(current) = stack.pop() {
        if current == target {
            return Ok(true);
        }
        if !visited.insert(current) {
            continue;
        }
        let mut rows = conn
            .query(
                "SELECT depends_on FROM task_dependencies WHERE task_id = ?1",
                params!(current),
            )
            .await?;
        while let Some(row) = rows.next().await? {
            stack.push(row.get(0)?);
        }
    }
    Ok(false)
}

/// The barrier-flagged predecessor ids of a task, in ascending order.
pub(crate) async fn barrier_predecessors(conn: &Connection, task_id: i64) -> Result<Vec<i64>> {
    let mut rows = conn
        .query(
            "SELECT depends_on FROM task_dependencies WHERE task_id = ?1 AND barrier = 1 \
             ORDER BY depends_on",
            params!(task_id),
        )
        .await?;
    let mut ids = Vec::new();
    while let Some(row) = rows.next().await? {
        ids.push(row.get(0)?);
    }
    Ok(ids)
}

/// All direct predecessor edges of a task in ascending `depends_on` order.
pub(crate) async fn direct_predecessors(
    conn: &Connection,
    task_id: i64,
) -> Result<Vec<TaskDependencyEdge>> {
    let mut rows = conn
        .query(
            "SELECT task_id, depends_on, barrier, created_at FROM task_dependencies \
             WHERE task_id = ?1 ORDER BY depends_on",
            params!(task_id),
        )
        .await?;
    let mut edges = Vec::new();
    while let Some(row) = rows.next().await? {
        edges.push(TaskDependencyEdge {
            task_id: row.get(0)?,
            depends_on: row.get(1)?,
            barrier: row.get::<i64>(2)? != 0,
            created_at: row.get(3)?,
        });
    }
    Ok(edges)
}
