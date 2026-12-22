//! Fenced worker claims: at most one active claim per task, monotonically
//! increasing fencing generations, and conservative write-scope coordination.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{DbError, Result};
use crate::migrate::unix_now;
use crate::tx::begin_immediate;
use do_harness_types::TaskClaimRecord;
use libsql::{Connection, Row, params};

use super::readiness::{BarrierEnv, task_readiness};

/// Loads the active (unreleased) claim for a task, if any.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn active_claim(conn: &Connection, task_id: i64) -> Result<Option<TaskClaimRecord>> {
    let mut rows = conn
        .query(
            "SELECT task_id, owner, claim_token, fence, write_scope, claimed_at \
             FROM task_claims WHERE task_id = ?1 AND released_at IS NULL",
            params!(task_id),
        )
        .await?;
    match rows.next().await? {
        Some(row) => Ok(Some(claim_from_row(&row)?)),
        None => Ok(None),
    }
}

/// Lists every claim row (active and released) in stable task order, so the
/// CLI can report active claims and the fencing history without a second
/// read.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_claims(conn: &Connection) -> Result<Vec<TaskClaimRecord>> {
    let mut rows = conn
        .query(
            "SELECT task_id, owner, claim_token, fence, write_scope, claimed_at, released_at \
             FROM task_claims ORDER BY task_id, fence",
            libsql::params::Params::None,
        )
        .await?;
    let mut claims = Vec::new();
    while let Some(row) = rows.next().await? {
        claims.push(claim_from_row(&row)?);
    }
    Ok(claims)
}

/// Atomically claims a task for `owner`.
///
/// Readiness (including the integration barrier, when the caller supplies the
/// environment it should be evaluated against), absence of another active
/// claim, and write-scope disjointness are all rechecked inside the same
/// `BEGIN IMMEDIATE` transaction as the claim row, so two racing processes
/// yield exactly one winner and the loser receives a typed reason.
///
/// The fencing generation increases with every claim on the task, so a claim
/// token minted before an explicit recovery can never release or complete a
/// newer claim.
///
/// # Errors
///
/// Returns a typed [`DbError::CoordinationGate`] when the task is not ready,
/// is already claimed, or a declared write scope overlaps (or cannot be
/// proven disjoint from) another active claim's scope; or a database failure.
pub async fn claim_task(
    conn: &Connection,
    task_id: i64,
    owner: &str,
    write_scope: Option<&str>,
    barrier_env: Option<&BarrierEnv>,
) -> Result<TaskClaimRecord> {
    if owner.trim().is_empty() {
        return Err(DbError::CoordinationRefused(
            "claim owner cannot be empty".into(),
        ));
    }
    let scope = match write_scope.map(str::trim) {
        Some("") => {
            return Err(DbError::CoordinationRefused(
                "declared write scope cannot be empty".into(),
            ));
        }
        scope => scope,
    };
    crate::retry_on_busy(3, || async {
        let tx = begin_immediate(conn).await?;
        let readiness = task_readiness(&tx, task_id, barrier_env).await?;
        if !readiness.ready {
            return Err(coordination_gate(task_id, &readiness));
        }
        if active_claim(&tx, task_id).await?.is_some() {
            return Err(DbError::CoordinationGate {
                task_id,
                reason: "claimed_by:another-worker".into(),
            });
        }
        ensure_scope_disjoint(&tx, task_id, scope).await?;
        let fence = last_fence(&tx, task_id).await? + 1;
        let now = unix_now();
        let token = mint_claim_token(task_id, fence, owner, now);
        tx.execute(
            "INSERT INTO task_claims (task_id, owner, claim_token, fence, write_scope, \
             claimed_at, released_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL) \
             ON CONFLICT(task_id) DO UPDATE SET owner = excluded.owner, \
             claim_token = excluded.claim_token, fence = excluded.fence, \
             write_scope = excluded.write_scope, claimed_at = excluded.claimed_at, \
             released_at = NULL",
            params!(task_id, owner, token.as_str(), fence, scope, now),
        )
        .await?;
        let record = TaskClaimRecord {
            task_id,
            owner: owner.to_owned(),
            claim_token: token,
            fence,
            write_scope: scope.map(ToOwned::to_owned),
            claimed_at: now,
            released_at: None,
        };
        tx.commit().await?;
        Ok(record)
    })
    .await
}

/// Releases the task's active claim, matching the presented token against the
/// current fenced claim first.
///
/// # Errors
///
/// Returns a typed gate failure when the task is not actively claimed, or the
/// token is stale (superseded by recovery and a newer claim) or simply wrong.
pub async fn release_task(conn: &Connection, task_id: i64, claim_token: &str) -> Result<()> {
    crate::retry_on_busy(3, || async {
        let tx = begin_immediate(conn).await?;
        let claim = active_claim(&tx, task_id)
            .await?
            .ok_or_else(|| DbError::CoordinationGate {
                task_id,
                reason: "not_claimed".into(),
            })?;
        if claim.claim_token != claim_token {
            return Err(DbError::CoordinationGate {
                task_id,
                reason: format!("stale_claim_token:current-fence-is-{}", claim.fence),
            });
        }
        tx.execute(
            "UPDATE task_claims SET released_at = ?2 WHERE task_id = ?1 AND released_at IS NULL",
            params!(task_id, unix_now()),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    })
    .await
}

/// Explicitly recovers an abandoned (orphaned) active claim.
///
/// There is no automatic reclaim while an old worker might still be writing:
/// recovery is a human decision, and this function only marks the claim
/// released. The next claim mints a higher fence, so the old worker's token
/// can never release or complete again.
///
/// # Errors
///
/// Returns a typed gate failure when the task has no active claim to recover.
pub async fn recover_claim(conn: &Connection, task_id: i64) -> Result<TaskClaimRecord> {
    crate::retry_on_busy(3, || async {
        let tx = begin_immediate(conn).await?;
        let claim = active_claim(&tx, task_id)
            .await?
            .ok_or_else(|| DbError::CoordinationGate {
                task_id,
                reason: "not_claimed".into(),
            })?;
        let released_at = unix_now();
        tx.execute(
            "UPDATE task_claims SET released_at = ?2 WHERE task_id = ?1 AND released_at IS NULL",
            params!(task_id, released_at),
        )
        .await?;
        tx.commit().await?;
        Ok(TaskClaimRecord {
            released_at: Some(released_at),
            ..claim
        })
    })
    .await
}

/// In-transaction claim authorization for task transitions: a task with an
/// active claim may only be advanced or completed with the matching fencing
/// token. An unclaimed task keeps its legacy flow unchanged.
pub(crate) async fn ensure_claim_authorized_on(
    conn: &Connection,
    task_id: i64,
    claim_token: Option<&str>,
) -> Result<()> {
    match active_claim(conn, task_id).await? {
        None => Ok(()),
        Some(claim) => match claim_token {
            Some(token) if token == claim.claim_token => Ok(()),
            _ => Err(DbError::CoordinationGate {
                task_id,
                reason: "claimed_by:another-worker".into(),
            }),
        },
    }
}

/// The highest fence ever recorded for the task (0 when never claimed).
async fn last_fence(conn: &Connection, task_id: i64) -> Result<i64> {
    let mut rows = conn
        .query(
            "SELECT MAX(fence) FROM task_claims WHERE task_id = ?1",
            params!(task_id),
        )
        .await?;
    match rows.next().await? {
        Some(row) => Ok(row.get::<Option<i64>>(0)?.unwrap_or(0)),
        None => Ok(0),
    }
}

/// Refuses a claim unless its declared scope is provably disjoint from every
/// other active claim's scope. An undeclared scope (or an incomparable pair)
/// is refused, never assumed safe: scopes are conservative coordination
/// hints, not proof of independence.
async fn ensure_scope_disjoint(conn: &Connection, task_id: i64, scope: Option<&str>) -> Result<()> {
    let others = list_claims(conn)
        .await?
        .into_iter()
        .filter(|claim| claim.released_at.is_none() && claim.task_id != task_id);
    for other in others {
        match (scope, other.write_scope.as_deref()) {
            (Some(mine), Some(theirs)) => {
                if !scopes_provably_disjoint(mine, theirs) {
                    return Err(DbError::CoordinationGate {
                        task_id,
                        reason: format!(
                            "scope_conflict:declared-scope-not-disjoint-from-task-{}",
                            other.task_id
                        ),
                    });
                }
            }
            _ => {
                return Err(DbError::CoordinationGate {
                    task_id,
                    reason: format!(
                        "scope_conflict:unknown-scope-overlaps-task-{}",
                        other.task_id
                    ),
                });
            }
        }
    }
    Ok(())
}

/// The literal (wildcard-free) prefix of a glob, or `None` when the glob has
/// no literal prefix at all. All matches of the glob start with this prefix.
fn literal_prefix(glob: &str) -> Option<&str> {
    let end = glob.find(['*', '?', '[']).unwrap_or(glob.len());
    if end == 0 { None } else { Some(&glob[..end]) }
}

/// Whether two globs are provably disjoint: their required literal prefixes
/// diverge at some shared position, so no string can match both. Anything
/// else (an empty prefix, containment, or incomparable patterns) is `false`.
fn scopes_provably_disjoint(a: &str, b: &str) -> bool {
    match (literal_prefix(a), literal_prefix(b)) {
        (Some(x), Some(y)) => {
            let shared = x.len().min(y.len());
            x.as_bytes()[..shared]
                .iter()
                .zip(y.as_bytes()[..shared].iter())
                .any(|(c, d)| c != d)
        }
        _ => false,
    }
}

/// Mints an opaque fencing token bound to one (task, fence) pair. The token is
/// coordination, not security authorization: it identifies a claim, never a
/// permission.
#[must_use]
pub fn mint_claim_token(task_id: i64, fence: i64, owner: &str, now: i64) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    use sha2::Digest as _;
    let nonce = COUNTER.fetch_add(1, Ordering::Relaxed);
    let material = format!(
        "claim|{task_id}|{fence}|{owner}|{now}|{}|{nonce}",
        std::process::id()
    );
    hex::encode(sha2::Sha256::digest(material.as_bytes()))
}

fn coordination_gate(task_id: i64, readiness: &do_harness_types::TaskReadiness) -> DbError {
    let codes: Vec<&str> = readiness
        .blockers
        .iter()
        .map(|blocker| blocker.code.as_str())
        .collect();
    DbError::CoordinationGate {
        task_id,
        reason: codes.join(","),
    }
}

fn claim_from_row(row: &Row) -> Result<TaskClaimRecord> {
    Ok(TaskClaimRecord {
        task_id: row.get(0)?,
        owner: row.get(1)?,
        claim_token: row.get(2)?,
        fence: row.get(3)?,
        write_scope: row.get(4)?,
        claimed_at: row.get(5)?,
        released_at: row.get(6)?,
    })
}

#[cfg(test)]
mod scope_tests {
    use super::*;

    #[test]
    fn divergent_prefixes_are_provably_disjoint() {
        assert!(scopes_provably_disjoint("src/a/**", "src/b/**"));
        assert!(scopes_provably_disjoint("docs/**", "crates/**"));
    }

    #[test]
    fn overlapping_contained_or_wild_prefixes_are_not_disjoint() {
        assert!(!scopes_provably_disjoint("src/a/**", "src/a/b/**"));
        assert!(!scopes_provably_disjoint("**", "docs/**"));
        assert!(!scopes_provably_disjoint("src/**", "**"));
    }

    #[test]
    fn a_shared_prefix_without_divergence_is_not_disjoint() {
        assert!(!scopes_provably_disjoint("src/x*", "src/x?"));
    }
}
