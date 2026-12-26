//! Repository layer for eval-run history and per-dimension rates.

use crate::error::{DbError, Result};
use crate::migrate::unix_now;
use do_harness_types::{EvalMode, SkillEvalDimRate, SkillEvalRun};
use libsql::{Connection, params};

mod bars;

pub use bars::{
    bless_grader_baseline, get_grader_baseline, get_lift_floor, get_skill_bar, list_grader_blesses,
    raise_lift_floor, raise_skill_bar, set_lift_floor,
};

/// Comparison identity recorded with one eval run (#878).
///
/// The db layer stores it opaquely: the schema and its canonical form belong to
/// the eval planner, which is the only producer, and storing JSON text here
/// keeps the storage crate free of eval policy.
#[derive(Debug, Clone)]
pub struct NewRunIdentity<'a> {
    /// Identity schema version the JSON was written under.
    pub version: u32,
    /// SHA-256 over `json`: the equality key two runs must share.
    pub digest: &'a str,
    /// Canonical identity JSON, so a mismatch can name the changed field.
    pub json: &'a str,
    /// SHA-256 over the graded subject's own guidance content.
    pub subject_digest: &'a str,
}

/// The comparison identity stored with one eval run (#878).
///
/// Kept beside [`SkillEvalRun`] rather than on it: that read model is published
/// on crates.io, and a constructible struct gaining a field breaks every
/// downstream exhaustive literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalRunIdentity {
    /// Identity schema version the JSON was written under.
    pub version: u32,
    /// SHA-256 over `json`: the equality key two runs must share.
    pub digest: String,
    /// Canonical identity JSON, so a mismatch can name the changed field.
    pub json: String,
    /// SHA-256 over the graded subject's own guidance content.
    pub subject_digest: Option<String>,
}

/// One recorded eval run together with the identity stored alongside it.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedRun {
    /// The run row, in the field set the released read model exposes.
    pub run: SkillEvalRun,
    /// Identity recorded with the run; `None` for a run recorded before
    /// identities existed, which a comparison reports instead of treating as
    /// equal.
    pub identity: Option<EvalRunIdentity>,
}

/// Insert parameters for a new skill-eval run.
#[derive(Debug, Clone)]
pub struct NewSkillEvalRun<'a> {
    /// Skill the evaluation belongs to.
    pub skill_name: &'a str,
    /// How the run executed (deterministic walkthrough or agent command).
    pub mode: EvalMode,
    /// Number of graded assertions in the run.
    pub graded: i64,
    /// Number of graded assertions that passed.
    pub passed: i64,
    /// Fraction of graded assertions that passed; `None` when nothing was
    /// graded.
    pub pass_rate: Option<f64>,
    /// Without-skill baseline pass rate for Skill Lift; `None` when lift
    /// was not measured.
    pub without_pass_rate: Option<f64>,
    /// Context-cost proxy: words in `SKILL.md` plus `references/`.
    pub skill_words: Option<i64>,
    /// Execution-cost proxy: walkthrough or agent wall time in seconds.
    pub walk_secs: Option<f64>,
}

/// Insert parameters for one dimension row of a skill-eval run.
#[derive(Debug, Clone)]
pub struct NewSkillEvalDimRate<'a> {
    /// Dimension wire name (`correctness`, `discoverability`, ...).
    pub dim: &'a str,
    /// Graded assertions in this dimension.
    pub graded: i64,
    /// Passing assertions in this dimension.
    pub passed: i64,
    /// Passing assertions in the without-skill baseline, when measured.
    pub without_passed: Option<i64>,
}

/// Appends a skill-eval run to the history table and returns its id.
///
/// Records no comparison identity: a run whose declared inputs are unknown is
/// inserted with the identity columns empty, and a later comparison reports
/// that rather than treating it as equal to anything.
///
/// # Errors
///
/// Returns an error when the insert statement fails.
pub async fn insert_skill_eval_run(conn: &Connection, run: &NewSkillEvalRun<'_>) -> Result<i64> {
    insert_run_row(conn, run, None).await
}

/// Appends a skill-eval run together with the identity recorded for it.
///
/// # Errors
///
/// Returns an error when the insert statement fails.
pub async fn insert_skill_eval_run_with_identity(
    conn: &Connection,
    run: &NewSkillEvalRun<'_>,
    identity: &NewRunIdentity<'_>,
) -> Result<i64> {
    insert_run_row(conn, run, Some(identity)).await
}

/// Inserts one `skill_eval_runs` row, with the identity columns left `NULL`
/// when the caller declared none.
async fn insert_run_row(
    conn: &Connection,
    run: &NewSkillEvalRun<'_>,
    identity: Option<&NewRunIdentity<'_>>,
) -> Result<i64> {
    let identity_version = identity.map(|identity| i64::from(identity.version));
    let identity_digest = identity.map(|identity| identity.digest);
    let identity_json = identity.map(|identity| identity.json);
    let subject_digest = identity.map(|identity| identity.subject_digest);
    let mut rows = conn
        .query(
            "INSERT INTO skill_eval_runs \
             (skill_name, mode, graded, passed, pass_rate, without_pass_rate, \
              skill_words, walk_secs, ran_at, identity_version, identity_digest, \
              identity_json, subject_digest) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) \
             RETURNING id",
            params!(
                run.skill_name,
                run.mode.as_str(),
                run.graded,
                run.passed,
                run.pass_rate,
                run.without_pass_rate,
                run.skill_words,
                run.walk_secs,
                unix_now(),
                identity_version,
                identity_digest,
                identity_json,
                subject_digest
            ),
        )
        .await?;
    let row = rows
        .next()
        .await?
        .ok_or_else(|| DbError::Invariant("run id vanished after insert".to_string()))?;
    Ok(row.get(0)?)
}

/// Lists a skill's evaluation runs in insertion order (oldest first).
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_skill_eval_runs(
    conn: &Connection,
    skill_name: &str,
) -> Result<Vec<SkillEvalRun>> {
    list_skill_eval_runs_page(conn, skill_name, None, 0).await
}

/// Lists a skill's evaluation runs with `LIMIT`/`OFFSET` paging (`limit: None`
/// returns every row).
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_skill_eval_runs_page(
    conn: &Connection,
    skill_name: &str,
    limit: Option<u32>,
    offset: u32,
) -> Result<Vec<SkillEvalRun>> {
    let mut rows = conn
        .query(
            "SELECT id, skill_name, mode, graded, passed, pass_rate, without_pass_rate, \
              skill_words, walk_secs, ran_at \
             FROM skill_eval_runs WHERE skill_name = ?1 ORDER BY id LIMIT ?2 OFFSET ?3",
            params!(skill_name, crate::bind_limit(limit), i64::from(offset)),
        )
        .await?;
    let mut runs = Vec::new();
    while let Some(row) = rows.next().await? {
        runs.push(run_from_row(&row)?);
    }
    Ok(runs)
}

/// Lists a skill's evaluation runs with the comparison identity recorded for
/// each, paged the same way as [`list_skill_eval_runs_page`].
///
/// # Errors
///
/// Returns an error when the query fails or a stored identity is malformed.
pub async fn list_recorded_runs_page(
    conn: &Connection,
    skill_name: &str,
    limit: Option<u32>,
    offset: u32,
) -> Result<Vec<RecordedRun>> {
    let mut rows = conn
        .query(
            "SELECT id, skill_name, mode, graded, passed, pass_rate, without_pass_rate, \
              skill_words, walk_secs, ran_at, identity_version, identity_digest, \
              identity_json, subject_digest \
             FROM skill_eval_runs WHERE skill_name = ?1 ORDER BY id LIMIT ?2 OFFSET ?3",
            params!(skill_name, crate::bind_limit(limit), i64::from(offset)),
        )
        .await?;
    let mut runs = Vec::new();
    while let Some(row) = rows.next().await? {
        runs.push(RecordedRun {
            run: run_from_row(&row)?,
            identity: identity_from_row(&row)?,
        });
    }
    Ok(runs)
}

/// Maps the identity columns of one `skill_eval_runs` row (`identity_version`,
/// `identity_digest`, `identity_json`, `subject_digest`) to an
/// [`EvalRunIdentity`].
///
/// A row recorded before identities existed has all four columns `null` and
/// yields `None`. A version that does not fit a `u32` is stored-data corruption,
/// not a row to skip: silently dropping it would make a broken identity look
/// like a missing one.
fn identity_from_row(row: &libsql::Row) -> Result<Option<EvalRunIdentity>> {
    let Some(version) = row.get::<Option<i64>>(10)? else {
        return Ok(None);
    };
    let version = u32::try_from(version).map_err(|_| {
        DbError::Invariant(format!("stored identity version {version} is not a u32"))
    })?;
    Ok(Some(EvalRunIdentity {
        version,
        digest: row.get(11)?,
        json: row.get(12)?,
        subject_digest: row.get(13)?,
    }))
}

/// Maps one `skill_eval_runs` row (`id`, `skill_name`, `mode`, `graded`,
/// `passed`, `pass_rate`, `without_pass_rate`, `skill_words`, `walk_secs`,
/// `ran_at`) to a [`SkillEvalRun`]. An unknown mode string is a stored-data
/// error rather than a silent default: degrading it to `deterministic` would
/// misreport an agent run as deterministic in the lift ratchet.
fn run_from_row(row: &libsql::Row) -> Result<SkillEvalRun> {
    let mode_raw: String = row.get(2)?;
    let mode = mode_raw
        .parse()
        .map_err(|_| DbError::InvalidEvalMode(mode_raw.clone()))?;
    Ok(SkillEvalRun {
        id: row.get(0)?,
        skill_name: row.get(1)?,
        mode,
        graded: row.get(3)?,
        passed: row.get(4)?,
        pass_rate: row.get(5)?,
        without_pass_rate: row.get(6)?,
        skill_words: row.get(7)?,
        walk_secs: row.get(8)?,
        ran_at: row.get(9)?,
    })
}

/// Returns a skill's most recent eval run, if any.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn latest_eval_run(conn: &Connection, skill_name: &str) -> Result<Option<SkillEvalRun>> {
    let mut rows = conn
        .query(
            "SELECT id, skill_name, mode, graded, passed, pass_rate, without_pass_rate, \
              skill_words, walk_secs, ran_at \
             FROM skill_eval_runs WHERE skill_name = ?1 ORDER BY id DESC LIMIT 1",
            params!(skill_name),
        )
        .await?;
    match rows.next().await? {
        Some(row) => Ok(Some(run_from_row(&row)?)),
        None => Ok(None),
    }
}

/// Persists one eval run's three tables atomically: the latest-per-skill row,
/// the append-only history row, and its per-dimension rates.
///
/// The three writes previously ran as independent statements from the caller,
/// so a crash between them could leave the `skill_evals` read model claiming a
/// run absent from the history (or missing its dimensions), and the bar ratchet
/// plus `metrics` would then compute from divergent data.
///
/// # Errors
///
/// Returns an error when any insert fails; all three roll back together.
pub async fn record_eval_run(
    conn: &Connection,
    latest: &crate::repo_skill_eval::NewSkillEval<'_>,
    run: &NewSkillEvalRun<'_>,
    dims: &[NewSkillEvalDimRate<'_>],
) -> Result<i64> {
    let tx = crate::tx::begin_immediate(conn).await?;
    crate::repo_skill_eval::insert_skill_eval(&tx, latest).await?;
    let run_id = insert_skill_eval_run(&tx, run).await?;
    insert_dim_rates_in_tx(&tx, run_id, dims).await?;
    tx.commit().await?;
    Ok(run_id)
}

/// Persists one eval run's three tables and the comparison identity recorded
/// with it, all in one transaction.
///
/// The identity has to commit with the score it describes: a run whose identity
/// lands but whose pass rate rolls back (or the reverse) is a row a later
/// comparison would pair against the wrong conditions.
///
/// # Errors
///
/// Returns an error when any insert fails; every write rolls back together.
pub async fn record_eval_run_with_identity(
    conn: &Connection,
    latest: &crate::repo_skill_eval::NewSkillEval<'_>,
    run: &NewSkillEvalRun<'_>,
    identity: &NewRunIdentity<'_>,
    dims: &[NewSkillEvalDimRate<'_>],
) -> Result<i64> {
    let tx = crate::tx::begin_immediate(conn).await?;
    crate::repo_skill_eval::insert_skill_eval(&tx, latest).await?;
    let run_id = insert_skill_eval_run_with_identity(&tx, run, identity).await?;
    insert_dim_rates_in_tx(&tx, run_id, dims).await?;
    tx.commit().await?;
    Ok(run_id)
}

/// Appends per-dimension breakdown rows for one eval run, atomically.
///
/// Opens its own immediate transaction, so a failure midway leaves no partial
/// rows. Callers already inside a transaction use the crate-private in-tx
/// variant instead; transactions do not nest.
///
/// # Errors
///
/// Returns an error when an insert fails; no rows are kept in that case.
pub async fn insert_dim_rates(
    conn: &Connection,
    run_id: i64,
    rates: &[NewSkillEvalDimRate<'_>],
) -> Result<()> {
    let tx = crate::tx::begin_immediate(conn).await?;
    insert_dim_rates_in_tx(&tx, run_id, rates).await?;
    tx.commit().await?;
    Ok(())
}

async fn insert_dim_rates_in_tx(
    conn: &Connection,
    run_id: i64,
    rates: &[NewSkillEvalDimRate<'_>],
) -> Result<()> {
    for rate in rates {
        conn.execute(
            "INSERT INTO skill_eval_dim_rates \
             (run_id, dim, graded, passed, without_passed) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params!(
                run_id,
                rate.dim,
                rate.graded,
                rate.passed,
                rate.without_passed
            ),
        )
        .await?;
    }
    Ok(())
}

/// Lists the per-dimension breakdown rows of one eval run, ordered by
/// dimension name.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn dim_rates_for_run(conn: &Connection, run_id: i64) -> Result<Vec<SkillEvalDimRate>> {
    let mut rows = conn
        .query(
            "SELECT run_id, dim, graded, passed, without_passed \
             FROM skill_eval_dim_rates WHERE run_id = ?1 ORDER BY dim",
            params!(run_id),
        )
        .await?;
    let mut rates = Vec::new();
    while let Some(row) = rows.next().await? {
        rates.push(SkillEvalDimRate {
            run_id: row.get(0)?,
            dim: row.get(1)?,
            graded: row.get(2)?,
            passed: row.get(3)?,
            without_passed: row.get(4)?,
        });
    }
    Ok(rates)
}

/// Per-skill aggregate over the append-only `skill_eval_runs` history,
/// computed in SQL so `metrics` does not issue one query per skill.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillEvalSummary {
    /// Skill name.
    pub skill_name: String,
    /// Number of recorded runs.
    pub runs: i64,
    /// Best pass rate across the history.
    pub best_pass_rate: Option<f64>,
    /// Most recent pass rate in the history.
    pub latest_pass_rate: Option<f64>,
}

/// Aggregates run counts and pass rates per skill, optionally ignoring runs
/// older than `since` (Unix seconds; [`None`] means all history).
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn skill_eval_summary(
    conn: &Connection,
    since: Option<i64>,
) -> Result<Vec<SkillEvalSummary>> {
    let mut rows = conn
        .query(
            "SELECT r.skill_name, COUNT(*), MAX(r.pass_rate), \
               (SELECT latest.pass_rate FROM skill_eval_runs latest \
                WHERE latest.skill_name = r.skill_name ORDER BY latest.id DESC LIMIT 1) \
             FROM skill_eval_runs r \
             WHERE (?1 IS NULL OR r.ran_at >= ?1) \
             GROUP BY r.skill_name ORDER BY r.skill_name",
            params!(since),
        )
        .await?;
    let mut summaries = Vec::new();
    while let Some(row) = rows.next().await? {
        summaries.push(SkillEvalSummary {
            skill_name: row.get(0)?,
            runs: row.get(1)?,
            best_pass_rate: row.get(2)?,
            latest_pass_rate: row.get(3)?,
        });
    }
    Ok(summaries)
}

/// The highest recorded pass rate across a skill's history, if any.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn max_pass_rate(conn: &Connection, skill_name: &str) -> Result<Option<f64>> {
    let mut rows = conn
        .query(
            "SELECT MAX(pass_rate) FROM skill_eval_runs WHERE skill_name = ?1",
            params!(skill_name),
        )
        .await?;
    match rows.next().await? {
        Some(row) => Ok(row.get(0)?),
        None => Ok(None),
    }
}

#[cfg(test)]
mod floor_tests;
#[cfg(test)]
mod tests;
