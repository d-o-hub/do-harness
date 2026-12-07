//! Repository layer for the `traces` table.

use crate::error::{DbError, Result};
use crate::migrate::unix_now;
use do_harness_types::Trace;
use libsql::{Connection, params};

/// Insert parameters for a new trace.
#[derive(Debug, Clone)]
pub struct NewTrace<'a> {
    /// Owning task id, when the trace belongs to a task.
    pub task_id: Option<i64>,
    /// Session identifier grouping related traces.
    pub session_id: &'a str,
    /// The command that was executed.
    pub command: Option<&'a str>,
    /// Error diff or failure output captured.
    pub error_diff: Option<&'a str>,
    /// Steps taken to resolve the failure.
    pub resolution_steps: Option<&'a str>,
}

/// Inserts a trace and returns its id.
///
/// # Errors
///
/// Returns an error when the insert statement fails.
pub async fn insert_trace(conn: &Connection, trace: &NewTrace<'_>) -> Result<i64> {
    let mut rows = conn
        .query(
            "INSERT INTO traces (task_id, session_id, command, error_diff, resolution_steps, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             RETURNING id",
            params!(
                trace.task_id,
                trace.session_id,
                trace.command,
                trace.error_diff,
                trace.resolution_steps,
                unix_now()
            ),
        )
        .await?;
    let row = rows
        .next()
        .await?
        .ok_or_else(|| DbError::Invariant("trace id vanished after insert".to_string()))?;
    Ok(row.get(0)?)
}

/// Lists traces for a session in insertion order.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_traces(conn: &Connection, session_id: &str) -> Result<Vec<Trace>> {
    list_traces_page(conn, session_id, None, 0).await
}

/// Lists the most recent traces owned by `task_id`, newest first.
///
/// A trace belongs to a task only through `traces.task_id`; session-scoped
/// traces that merely mention the task are deliberately not included.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_traces_for_task(
    conn: &Connection,
    task_id: i64,
    limit: Option<u32>,
) -> Result<Vec<Trace>> {
    let mut rows = conn
        .query(
            "SELECT id, task_id, session_id, command, error_diff, resolution_steps, created_at \
             FROM traces WHERE task_id = ?1 ORDER BY id DESC LIMIT ?2",
            params!(task_id, crate::bind_limit(limit)),
        )
        .await?;
    let mut traces = Vec::new();
    while let Some(row) = rows.next().await? {
        traces.push(Trace {
            id: row.get(0)?,
            task_id: row.get(1)?,
            session_id: row.get(2)?,
            command: row.get(3)?,
            error_diff: row.get(4)?,
            resolution_steps: row.get(5)?,
            created_at: row.get(6)?,
        });
    }
    Ok(traces)
}

/// Counts traces owned by `task_id`.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn count_traces_for_task(conn: &Connection, task_id: i64) -> Result<i64> {
    let mut rows = conn
        .query(
            "SELECT COUNT(*) FROM traces WHERE task_id = ?1",
            params!(task_id),
        )
        .await?;
    match rows.next().await? {
        Some(row) => Ok(row.get(0)?),
        None => Ok(0),
    }
}

/// Lists traces for a session with `LIMIT`/`OFFSET` paging (`limit: None`
/// returns every row).
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_traces_page(
    conn: &Connection,
    session_id: &str,
    limit: Option<u32>,
    offset: u32,
) -> Result<Vec<Trace>> {
    let mut rows = conn
        .query(
            "SELECT id, task_id, session_id, command, error_diff, resolution_steps, created_at \
             FROM traces WHERE session_id = ?1 ORDER BY id LIMIT ?2 OFFSET ?3",
            params!(session_id, crate::bind_limit(limit), i64::from(offset)),
        )
        .await?;
    let mut traces = Vec::new();
    while let Some(row) = rows.next().await? {
        traces.push(Trace {
            id: row.get(0)?,
            task_id: row.get(1)?,
            session_id: row.get(2)?,
            command: row.get(3)?,
            error_diff: row.get(4)?,
            resolution_steps: row.get(5)?,
            created_at: row.get(6)?,
        });
    }
    Ok(traces)
}

/// Fetches a trace by id.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn get_trace(conn: &Connection, id: i64) -> Result<Option<Trace>> {
    let mut rows = conn
        .query(
            "SELECT id, task_id, session_id, command, error_diff, resolution_steps, created_at \
             FROM traces WHERE id = ?1",
            params!(id),
        )
        .await?;
    let row = rows.next().await?;
    let Some(row) = row else {
        return Ok(None);
    };
    Ok(Some(Trace {
        id: row.get(0)?,
        task_id: row.get(1)?,
        session_id: row.get(2)?,
        command: row.get(3)?,
        error_diff: row.get(4)?,
        resolution_steps: row.get(5)?,
        created_at: row.get(6)?,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn insert_trace_roundtrips_and_lists_by_session() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::migrate::connect_and_migrate(dir.path())
            .await
            .unwrap();
        insert_trace(
            &conn,
            &NewTrace {
                task_id: None,
                session_id: "s1",
                command: Some("cargo check"),
                error_diff: Some("E0308"),
                resolution_steps: Some("added lifetime"),
            },
        )
        .await
        .unwrap();

        let traces = list_traces(&conn, "s1").await.unwrap();
        assert_eq!(traces.len(), 1);
        assert_eq!(traces[0].command.as_deref(), Some("cargo check"));
        assert_eq!(traces[0].error_diff.as_deref(), Some("E0308"));
        assert_eq!(list_traces(&conn, "s2").await.unwrap().len(), 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn get_trace_returns_inserted_trace() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::migrate::connect_and_migrate(dir.path())
            .await
            .unwrap();
        let id = insert_trace(
            &conn,
            &NewTrace {
                task_id: None,
                session_id: "s1",
                command: Some("cargo check"),
                error_diff: Some("E0308"),
                resolution_steps: Some("added lifetime"),
            },
        )
        .await
        .unwrap();

        let trace = get_trace(&conn, id).await.unwrap().unwrap();
        assert_eq!(trace.id, id);
        assert_eq!(trace.task_id, None);
        assert_eq!(trace.session_id, "s1");
        assert_eq!(trace.command.as_deref(), Some("cargo check"));
        assert_eq!(trace.error_diff.as_deref(), Some("E0308"));
        assert_eq!(trace.resolution_steps.as_deref(), Some("added lifetime"));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn get_trace_returns_none_for_missing_id() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::migrate::connect_and_migrate(dir.path())
            .await
            .unwrap();
        assert!(get_trace(&conn, 999).await.unwrap().is_none());
    }
}

/// Why a stored trace matched a `find` query, with a bounded excerpt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TraceMatch {
    /// The stored trace.
    #[serde(flatten)]
    pub trace: Trace,
    /// The field that matched: `command`, `error_diff`, or `resolution_steps`.
    pub field: &'static str,
    /// A bounded excerpt around the first match, so a caller can judge it
    /// without printing the whole record.
    pub excerpt: String,
}

/// The longest excerpt `find_traces` returns, in characters.
const MAX_EXCERPT_CHARS: usize = 160;

/// Escapes a literal for `LIKE` with `ESCAPE '\'`.
///
/// `%` and `_` are wildcards to `SQLite`; an agent searching for a literal
/// `100%` or `snake_case` must not get every row back. The escape character
/// itself is escaped first so the result is unambiguous.
fn escape_like(literal: &str) -> String {
    literal
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// A bounded excerpt of `value` around its first case-insensitive match.
fn excerpt(value: &str, needle: &str) -> String {
    let characters: Vec<char> = value.chars().collect();
    let lowered = value.to_lowercase();
    let hit_chars = lowered
        .find(&needle.to_lowercase())
        .map_or(0, |byte| lowered[..byte].chars().count());
    let half = MAX_EXCERPT_CHARS / 2;
    let start = hit_chars.saturating_sub(half);
    let end = (start + MAX_EXCERPT_CHARS).min(characters.len());
    let mut text: String = characters[start..end].iter().collect();
    if start > 0 {
        text = format!("…{text}");
    }
    if end < characters.len() {
        text.push('…');
    }
    text
}

/// Finds traces whose command, error diff, or resolution steps contain `query`.
///
/// The query is bound as a parameter and escaped for `LIKE`, so punctuation
/// such as `%` and `_` is matched literally and no caller input reaches the SQL
/// text. Ordering is newest first with the id as the tie-break, so a repeated
/// call returns the same rows in the same order. A trace that matches in two
/// fields yields one row per field.
///
/// `limit` bounds the rows returned, not only the traces scanned: the query
/// reads at most that many traces (newest first) and collection stops once that
/// many matches are in hand, so `--limit 1` means one row rather than one trace
/// that may report two.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn find_traces(
    conn: &Connection,
    query: &str,
    limit: Option<u32>,
) -> Result<Vec<TraceMatch>> {
    let pattern = format!("%{}%", escape_like(query));
    let mut rows = conn
        .query(
            "SELECT id, task_id, session_id, command, error_diff, resolution_steps, created_at \
             FROM traces \
             WHERE command LIKE ?1 ESCAPE '\\' \
                OR error_diff LIKE ?1 ESCAPE '\\' \
                OR resolution_steps LIKE ?1 ESCAPE '\\' \
             ORDER BY id DESC LIMIT ?2",
            params!(pattern, crate::bind_limit(limit)),
        )
        .await?;
    let mut matches: Vec<TraceMatch> = Vec::new();
    let ceiling = limit.map(|value| value as usize);
    while let Some(row) = rows.next().await? {
        if ceiling.is_some_and(|ceiling| matches.len() >= ceiling) {
            break;
        }
        let trace = Trace {
            id: row.get(0)?,
            task_id: row.get(1)?,
            session_id: row.get(2)?,
            command: row.get(3)?,
            error_diff: row.get(4)?,
            resolution_steps: row.get(5)?,
            created_at: row.get(6)?,
        };
        for (field, value) in [
            ("command", trace.command.as_deref()),
            ("error_diff", trace.error_diff.as_deref()),
            ("resolution_steps", trace.resolution_steps.as_deref()),
        ] {
            let Some(value) = value else { continue };
            if value.to_lowercase().contains(&query.to_lowercase()) {
                if ceiling.is_some_and(|ceiling| matches.len() >= ceiling) {
                    break;
                }
                matches.push(TraceMatch {
                    excerpt: excerpt(value, query),
                    field,
                    trace: trace.clone(),
                });
            }
        }
    }
    Ok(matches)
}
