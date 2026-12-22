//! Integration barrier receipts (#753 item 4): proof that the *combined*
//! predecessor changes were verified in the designated integration checkout
//! by the configured strict signal set. No worker's individual green result
//! is ever sufficient.

use crate::error::{DbError, Result};
use crate::migrate::unix_now;
use crate::tx::begin_immediate;
use do_harness_types::{BarrierPredecessor, BarrierReceipt, ReadinessBlocker};
use libsql::{Connection, params};

use super::deps::barrier_predecessors;
use super::readiness::BarrierEnv;

/// Fingerprint binding a receipt to the exact integrated revision, the strict
/// signal policy, and the predecessor identities with their accepted
/// revisions. Changing any input changes the fingerprint, so stale evidence
/// cannot be replayed against a new integration base.
#[must_use]
pub fn barrier_input_fingerprint(
    revision: &str,
    policy_fingerprint: &str,
    predecessors: &[BarrierPredecessor],
) -> String {
    use sha2::Digest as _;
    let mut material = format!("barrier|v1|{revision}|{policy_fingerprint}");
    for predecessor in predecessors {
        use std::fmt::Write as _;
        let _ = write!(
            material,
            "|{}:{}",
            predecessor.task_id, predecessor.revision
        );
    }
    hex::encode(sha2::Sha256::digest(material.as_bytes()))
}

/// Records (or re-records after re-verification) a barrier receipt for a
/// task in one immediate transaction.
///
/// The receipt is refused unless its predecessor identities match the task's
/// barrier-flagged dependency set exactly (wrong-scope evidence is rejected)
/// and every named predecessor is `done`. Vacuous receipts (an empty
/// predecessor set for a task with barrier dependencies) cannot pass the
/// identity check.
///
/// # Errors
///
/// Returns a typed [`DbError::CoordinationRefused`] for a missing task,
/// wrong-scope, or not-yet-done predecessors, or a database failure.
pub async fn record_barrier(
    conn: &Connection,
    task_id: i64,
    revision: &str,
    policy_fingerprint: &str,
    predecessors: Vec<BarrierPredecessor>,
) -> Result<BarrierReceipt> {
    let predecessors = &predecessors;
    crate::retry_on_busy(3, || async {
        let tx = begin_immediate(conn).await?;
        let receipt = record_barrier_checked(
            &tx,
            task_id,
            revision,
            policy_fingerprint,
            predecessors.clone(),
        )
        .await?;
        tx.commit().await?;
        Ok(receipt)
    })
    .await
}

/// Transaction body for [`record_barrier`], exported for callers that already
/// hold a transaction.
pub(crate) async fn record_barrier_checked(
    conn: &Connection,
    task_id: i64,
    revision: &str,
    policy_fingerprint: &str,
    mut predecessors: Vec<BarrierPredecessor>,
) -> Result<BarrierReceipt> {
    if crate::get_task(conn, task_id).await?.is_none() {
        return Err(DbError::CoordinationRefused(format!(
            "task {task_id} does not exist"
        )));
    }
    predecessors.sort();
    let expected = barrier_predecessors(conn, task_id).await?;
    let presented: Vec<i64> = predecessors.iter().map(|p| p.task_id).collect();
    if expected.is_empty() {
        return Err(DbError::CoordinationRefused(format!(
            "task {task_id} has no barrier-flagged dependencies; a receipt would be vacuous"
        )));
    }
    if expected != presented {
        return Err(DbError::CoordinationRefused(format!(
            "receipt predecessors {presented:?} do not match barrier dependencies {expected:?}"
        )));
    }
    for predecessor in &predecessors {
        let Some(task) = crate::get_task(conn, predecessor.task_id).await? else {
            return Err(DbError::CoordinationRefused(format!(
                "predecessor {} does not exist",
                predecessor.task_id
            )));
        };
        if task.status != do_harness_types::TaskState::Done {
            return Err(DbError::CoordinationRefused(format!(
                "predecessor {} is {}; combined work can only be verified after every predecessor is done",
                predecessor.task_id,
                task.status.as_str()
            )));
        }
    }
    let input_fingerprint = barrier_input_fingerprint(revision, policy_fingerprint, &predecessors);
    let verified_at = unix_now();
    conn.execute(
        "INSERT INTO task_barrier_receipts (task_id, revision, policy_fingerprint, \
         input_fingerprint, predecessors, verified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(task_id) DO UPDATE SET revision = excluded.revision, \
         policy_fingerprint = excluded.policy_fingerprint, \
         input_fingerprint = excluded.input_fingerprint, \
         predecessors = excluded.predecessors, verified_at = excluded.verified_at",
        params!(
            task_id,
            revision,
            policy_fingerprint,
            input_fingerprint.as_str(),
            serde_json::to_string(&predecessors)
                .map_err(|err| DbError::Invariant(err.to_string()))?,
            verified_at
        ),
    )
    .await?;
    Ok(BarrierReceipt {
        task_id,
        revision: revision.to_owned(),
        policy_fingerprint: policy_fingerprint.to_owned(),
        input_fingerprint,
        predecessors,
        verified_at,
    })
}

/// Loads every barrier receipt in stable task order.
///
/// # Errors
///
/// Returns an error when the query fails or a stored payload is invalid.
pub async fn list_barrier_receipts(conn: &Connection) -> Result<Vec<BarrierReceipt>> {
    let mut rows = conn
        .query(
            "SELECT task_id, revision, policy_fingerprint, input_fingerprint, predecessors, \
             verified_at FROM task_barrier_receipts ORDER BY task_id",
            libsql::params::Params::None,
        )
        .await?;
    let mut receipts = Vec::new();
    while let Some(row) = rows.next().await? {
        let stored: String = row.get(4)?;
        receipts.push(BarrierReceipt {
            task_id: row.get(0)?,
            revision: row.get(1)?,
            policy_fingerprint: row.get(2)?,
            input_fingerprint: row.get(3)?,
            predecessors: serde_json::from_str(&stored)
                .map_err(|err| DbError::Invariant(err.to_string()))?,
            verified_at: row.get(5)?,
        });
    }
    Ok(receipts)
}

/// The stored receipt for a task, when one exists.
pub(crate) async fn stored_receipt(
    conn: &Connection,
    task_id: i64,
) -> Result<Option<BarrierReceipt>> {
    Ok(list_barrier_receipts(conn)
        .await?
        .into_iter()
        .find(|receipt| receipt.task_id == task_id))
}

/// Barrier blockers for the readiness projection: deterministic, fail-closed
/// codes a human or client can act on.
pub(crate) async fn barrier_blockers(
    conn: &Connection,
    task_id: i64,
    barrier_env: Option<&BarrierEnv>,
) -> Result<Vec<ReadinessBlocker>> {
    let expected = barrier_predecessors(conn, task_id).await?;
    if expected.is_empty() {
        return Ok(Vec::new());
    }
    let Some(receipt) = stored_receipt(conn, task_id).await? else {
        return Ok(vec![ReadinessBlocker {
            code: "barrier_missing".into(),
            detail: "combined predecessor work has no verified integration receipt".into(),
        }]);
    };
    let Some(env) = barrier_env else {
        return Ok(vec![ReadinessBlocker {
            code: "barrier_revision_unknown".into(),
            detail: "the integration revision or policy could not be determined".into(),
        }]);
    };
    let Some(revision) = env.revision.as_deref() else {
        return Ok(vec![ReadinessBlocker {
            code: "barrier_revision_unknown".into(),
            detail: "the integration revision could not be determined".into(),
        }]);
    };
    if receipt.revision != revision || receipt.policy_fingerprint != env.policy_fingerprint {
        return Ok(vec![ReadinessBlocker {
            code: "barrier_stale".into(),
            detail: format!(
                "receipt is bound to revision {} / policy {}, not the current revision / policy",
                receipt.revision, receipt.policy_fingerprint
            ),
        }]);
    }
    let presented: Vec<i64> = receipt.predecessors.iter().map(|p| p.task_id).collect();
    if presented != expected
        || receipt.input_fingerprint
            != barrier_input_fingerprint(
                &receipt.revision,
                &receipt.policy_fingerprint,
                &receipt.predecessors,
            )
    {
        return Ok(vec![ReadinessBlocker {
            code: "barrier_mismatch".into(),
            detail: "receipt predecessors or fingerprint do not match the current \
                     barrier dependencies"
                .into(),
        }]);
    }
    Ok(Vec::new())
}

/// In-transaction barrier gate for task transitions: refuses a completion
/// whose integration evidence is missing, stale, vacuous, or wrong-scope.
pub(crate) async fn ensure_barrier_satisfied_on(
    conn: &Connection,
    task_id: i64,
    barrier_env: Option<&BarrierEnv>,
) -> Result<()> {
    let blockers = barrier_blockers(conn, task_id, barrier_env).await?;
    if blockers.is_empty() {
        return Ok(());
    }
    let codes: Vec<&str> = blockers.iter().map(|b| b.code.as_str()).collect();
    Err(DbError::CoordinationGate {
        task_id,
        reason: codes.join(","),
    })
}
