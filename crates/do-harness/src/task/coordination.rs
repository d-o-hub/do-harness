//! `do-harness task` coordination commands (#753): readiness, claims, and
//! integration barriers for cooperating local coding agents.
//!
//! The host continues to launch agents and manage sessions; these commands are
//! the cooperative reservation protocol a host (or a human) opts into. A
//! client without parallel capabilities follows the same contract
//! sequentially, and a repo that never issues these commands keeps its exact
//! legacy behavior.
//!
//! Every command here is a thin, typed wrapper over the transactional
//! `do-harness-db` coordination repository: validation and the write happen
//! inside one `BEGIN IMMEDIATE` transaction, so two racing CLI processes get
//! exactly one winner and the loser a typed reason.

use std::path::Path;

use anyhow::{Context, Result, bail};
use do_harness_types::BarrierPredecessor;

use crate::report::{Format, json_compact, json_pretty};

/// Renders a JSON document in the requested format.
fn render<T: serde::Serialize + ?Sized>(value: &T, format: Format) -> Result<String> {
    match format {
        Format::Json => json_pretty(value),
        Format::Text => json_compact(value),
    }
}

/// The deterministic strict-signal policy fingerprint a barrier receipt is
/// bound to: the `verification` signal set's strict (severity `error`)
/// sensors with their exact argv, canonically ordered. A policy edit changes
/// the fingerprint, which invalidates existing receipts instead of letting
/// stale green evidence authorize a start.
fn strict_policy_fingerprint(root: &Path) -> Result<String> {
    use sha2::Digest as _;
    let cfg = crate::config::load_sync(root)?;
    let mut policy: Vec<(String, Vec<String>)> = cfg
        .signal_sets
        .get("verification")
        .into_iter()
        .flatten()
        .filter_map(|name| cfg.sensors.iter().find(|sensor| &sensor.name == name))
        .filter(|sensor| sensor.effective_severity() == crate::config::SensorSeverity::Error)
        .map(|sensor| (sensor.name.clone(), sensor.argv.clone()))
        .collect();
    policy.sort();
    let material = serde_json::to_string(&policy).unwrap_or_default();
    Ok(hex::encode(sha2::Sha256::digest(material.as_bytes())))
}

/// Builds the barrier environment: the revision of the integration checkout
/// (explicit override first, then the workspace `HEAD`) and the current
/// strict policy fingerprint. An undeterminable revision stays `None`, which
/// fails the barrier closed.
pub(crate) fn barrier_env(
    root: &Path,
    revision: Option<&str>,
) -> Result<do_harness_db::BarrierEnv> {
    Ok(do_harness_db::BarrierEnv {
        revision: revision
            .map(ToOwned::to_owned)
            .or_else(|| crate::provenance::git_revision(root)),
        policy_fingerprint: strict_policy_fingerprint(root)?,
    })
}

/// `task ready`: the deterministic readiness projection for one task, or for
/// every task when no id is given, in stable task-id order.
///
/// Read-only: it never migrates, never writes, and never runs a sensor.
///
/// # Errors
///
/// Returns an error when the state database cannot be read.
pub async fn run_ready(
    root: &Path,
    id: Option<i64>,
    revision: Option<String>,
    format: Format,
) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let env = barrier_env(root, revision.as_deref())?;
    if let Some(id) = id {
        // A single-task query prints one object, so a worker can pipe it
        // straight into a JSON reader without unwrapping an array.
        let report = do_harness_db::task_readiness(&conn, id, Some(&env)).await?;
        println!("{}", render(&report, format)?);
        return Ok(());
    }
    let mut reports = Vec::new();
    for task in do_harness_db::list_tasks(&conn).await? {
        reports.push(do_harness_db::task_readiness(&conn, task.id, Some(&env)).await?);
    }
    println!("{}", render(&reports, format)?);
    Ok(())
}

/// `task claim`: atomically claim a task for an opaque owner id.
///
/// # Errors
///
/// Returns a typed refusal when the task is not ready, already claimed, or
/// the declared scope overlaps another active claim.
pub async fn run_claim(
    root: &Path,
    id: i64,
    owner: &str,
    write_scope: Option<String>,
    revision: Option<String>,
) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let env = barrier_env(root, revision.as_deref())?;
    let claim = do_harness_db::claim_task(&conn, id, owner, write_scope.as_deref(), Some(&env))
        .await
        .map_err(|err| anyhow::anyhow!("claim refused for task {id}: {err}"))?;
    // The token is printed once for the claiming worker only; every later
    // release or completion must present it.
    println!("{}", render(&claim, Format::Json)?);
    Ok(())
}

/// `task release`: release the caller's own claim.
///
/// # Errors
///
/// Returns a typed refusal when the task is not claimed or the token is
/// stale (superseded by recovery and a newer claim).
pub async fn run_release(root: &Path, id: i64, claim_token: &str) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    do_harness_db::release_task(&conn, id, claim_token)
        .await
        .map_err(|err| anyhow::anyhow!("release refused for task {id}: {err}"))?;
    println!("Released claim on task {id}");
    Ok(())
}

/// `task recover`: explicitly recover an abandoned claim. There is no
/// automatic reclaim while an old worker might still be writing; recovery is
/// a deliberate human (or host) decision.
///
/// # Errors
///
/// Returns a typed refusal when the task has no active claim.
pub async fn run_recover(root: &Path, id: i64) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let recovered = do_harness_db::recover_claim(&conn, id)
        .await
        .map_err(|err| anyhow::anyhow!("recovery refused for task {id}: {err}"))?;
    println!(
        "Recovered claim on task {id} (owner {}, fence {}); the old worker's token is now stale",
        recovered.owner, recovered.fence
    );
    Ok(())
}

/// `task claims`: report active claims (and recent releases) in stable task
/// order. An active claim whose worker has gone away is reported as orphaned;
/// it is never reclaimed automatically.
///
/// # Errors
///
/// Returns an error when the state database cannot be read.
pub async fn run_claims(root: &Path, format: Format) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let claims = do_harness_db::list_claims(&conn).await?;
    println!("{}", render(&claims, format)?);
    Ok(())
}

/// `task dep add`: declare that a task must not start before another is done.
///
/// # Errors
///
/// Returns a typed refusal for self edges, missing tasks, duplicate edges,
/// cycles, and edits that touch a claimed task.
pub async fn run_dep_add(root: &Path, id: i64, on: i64, barrier: bool) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    do_harness_db::add_dependency(&conn, id, on, barrier)
        .await
        .map_err(|err| anyhow::anyhow!("dependency refused: {err}"))?;
    println!(
        "Task {id} now depends on task {on}{}",
        if barrier {
            " (integration barrier required)"
        } else {
            ""
        }
    );
    Ok(())
}

/// `task dep remove`: remove a dependency edge.
///
/// # Errors
///
/// Returns a typed refusal when the edge is missing or a task is claimed.
pub async fn run_dep_remove(root: &Path, id: i64, on: i64) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    do_harness_db::remove_dependency(&conn, id, on)
        .await
        .map_err(|err| anyhow::anyhow!("dependency refused: {err}"))?;
    println!("Task {id} no longer depends on task {on}");
    Ok(())
}

/// `task dep list`: every dependency edge in stable order.
///
/// # Errors
///
/// Returns an error when the state database cannot be read.
pub async fn run_dep_list(root: &Path, format: Format) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let edges = do_harness_db::list_dependencies(&conn).await?;
    println!("{}", render(&edges, format)?);
    Ok(())
}

/// Parses one `--predecessor id=revision` argument.
fn parse_predecessor(spec: &str) -> Result<BarrierPredecessor> {
    let (id, revision) = spec
        .split_once('=')
        .with_context(|| format!("predecessor '{spec}' must be <task-id>=<revision>"))?;
    let id: i64 = id
        .trim()
        .parse()
        .with_context(|| format!("predecessor '{spec}' has a non-numeric task id"))?;
    if revision.trim().is_empty() {
        bail!("predecessor '{spec}' has an empty revision");
    }
    Ok(BarrierPredecessor {
        task_id: id,
        revision: revision.trim().to_owned(),
    })
}

/// `task barrier`: record the integration barrier receipt for a task, after
/// the caller combined the predecessor changes in the designated integration
/// checkout and verified them with the configured strict signal set.
///
/// The receipt is bound to the exact integrated revision, the current strict
/// policy fingerprint, and the predecessor identities with their accepted
/// revisions. It never copies patches, merges, or launches agents; the
/// caller performs the integration and supplies the observed revision.
///
/// # Errors
///
/// Returns a typed refusal for vacuous, wrong-scope, or not-yet-done
/// predecessor evidence.
pub async fn run_barrier(
    root: &Path,
    id: i64,
    revision: String,
    predecessors: Vec<String>,
) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let policy = strict_policy_fingerprint(root)?;
    let parsed = predecessors
        .iter()
        .map(|spec| parse_predecessor(spec))
        .collect::<Result<Vec<_>>>()?;
    let receipt = do_harness_db::record_barrier(&conn, id, &revision, &policy, parsed)
        .await
        .map_err(|err| anyhow::anyhow!("barrier refused for task {id}: {err}"))?;
    println!("{}", render(&receipt, Format::Json)?);
    Ok(())
}

/// Coordination view for `task context`: bounded readiness and claim facts.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CoordinationView {
    /// Whether the task may be claimed and started now.
    pub ready: bool,
    /// Blockers, in the repository's stable order.
    pub blockers: Vec<do_harness_types::ReadinessBlocker>,
    /// Active claim owner, when one exists.
    pub claim_owner: Option<String>,
    /// Active claim fencing generation, when one exists.
    pub claim_fence: Option<i64>,
    /// Direct predecessor ids, ascending.
    pub depends_on: Vec<i64>,
}

/// Builds the coordination section for one task; `None` when the task has no
/// coordination facts at all, so the context document stays unchanged for
/// uncoordinated tasks.
pub(crate) async fn view_for(
    conn: &do_harness_db::Connection,
    root: &Path,
    id: i64,
) -> Result<Option<CoordinationView>> {
    let edges = do_harness_db::list_dependencies(conn).await?;
    let claims = do_harness_db::list_claims(conn).await?;
    let has_edges = edges.iter().any(|edge| edge.task_id == id);
    let claim = claims
        .iter()
        .find(|claim| claim.task_id == id && claim.released_at.is_none());
    if !has_edges && claim.is_none() {
        return Ok(None);
    }
    let env = barrier_env(root, None)?;
    let readiness = do_harness_db::task_readiness(conn, id, Some(&env)).await?;
    Ok(Some(CoordinationView {
        ready: readiness.ready,
        blockers: readiness.blockers,
        claim_owner: claim.map(|claim| claim.owner.clone()),
        claim_fence: claim.map(|claim| claim.fence),
        depends_on: edges
            .iter()
            .filter(|edge| edge.task_id == id)
            .map(|edge| edge.depends_on)
            .collect(),
    }))
}

/// Claim gate for the mutating task transitions (`advance`, `done`): a task
/// with an active claim may only transition with its fencing token, and a
/// claimed task with an unknown token fails early with an actionable message.
/// Returns the claim token the caller presented (already validated against
/// the active claim) so the in-transaction gate can recheck it.
pub(crate) async fn transition_claim_token(
    conn: &do_harness_db::Connection,
    id: i64,
    presented: Option<&str>,
) -> Result<Option<String>> {
    match do_harness_db::active_claim(conn, id).await? {
        None => Ok(None),
        Some(claim) => match presented {
            Some(token) if token == claim.claim_token => Ok(Some(token.to_owned())),
            _ => bail!(
                "task {id} is claimed by {} (fence {}); present its claim token with --claim to \
                 advance or complete it",
                claim.owner,
                claim.fence
            ),
        },
    }
}
