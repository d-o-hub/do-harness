//! Interaction trace recording for `do-harness trace`.

use std::path::Path;

use anyhow::{Context, Result};

use crate::report::Format;

/// Insert parameters for a new trace.
#[derive(Debug, Clone)]
pub struct TraceOpts<'a> {
    /// Owning task id, when the trace belongs to a task.
    pub task_id: Option<i64>,
    /// Session identifier grouping related traces.
    pub session: &'a str,
    /// The command that was executed.
    pub command: Option<&'a str>,
    /// Error diff or failure output captured.
    pub error_diff: Option<&'a str>,
    /// Steps taken to resolve the failure.
    pub resolution_steps: Option<&'a str>,
}

/// Inserts a trace and returns its id.
pub async fn add_trace(root: &Path, opts: &TraceOpts<'_>) -> Result<i64> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let id = do_harness_db::insert_trace(
        &conn,
        &do_harness_db::NewTrace {
            task_id: opts.task_id,
            session_id: opts.session,
            command: opts.command,
            error_diff: opts.error_diff,
            resolution_steps: opts.resolution_steps,
        },
    )
    .await?;
    Ok(id)
}

/// Prints the traces of a session in the requested format.
pub async fn list_traces(root: &Path, session: &str, format: Format) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let traces = do_harness_db::list_traces(&conn, session).await?;
    match format {
        Format::Text => {
            for trace in &traces {
                let command = trace.command.as_deref().unwrap_or("(no command)");
                let task = match trace.task_id {
                    Some(id) => id.to_string(),
                    None => "-".to_owned(),
                };
                println!("{}: {command} session={session} task={task}", trace.id);
                if let Some(diff) = &trace.error_diff {
                    println!("    error_diff: {diff}");
                }
                if let Some(steps) = &trace.resolution_steps {
                    println!("    resolution_steps: {steps}");
                }
            }
        }
        Format::Json => {
            println!(
                "{}",
                serde_json::to_string(&traces).context("failed to serialize traces")?
            );
        }
    }
    Ok(())
}

fn redact_session_id(session_id: &str) -> String {
    let visible: String = session_id.chars().take(4).collect();
    if session_id.chars().count() > 4 {
        format!("{visible}…")
    } else if visible.is_empty() {
        "(empty)".to_owned()
    } else {
        visible
    }
}

/// Finds recorded traces by a literal fragment and prints where each matched.
///
/// The gap this fills (#733): an agent holding an error fragment but no session
/// ID had to enumerate sessions and read unrelated records, so the retry
/// guidance could not be followed cheaply.
pub async fn find_traces(
    root: &Path,
    query: &str,
    limit: Option<u32>,
    format: Format,
) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let matches = do_harness_db::find_traces(&conn, query, limit).await?;
    match format {
        Format::Text => {
            for found in &matches {
                let task = match found.trace.task_id {
                    Some(id) => id.to_string(),
                    None => "-".to_owned(),
                };
                let session = redact_session_id(&found.trace.session_id);
                println!(
                    "{}: {} session={} task={task} {}",
                    found.trace.id, found.field, session, found.excerpt
                );
            }
            if matches.is_empty() {
                eprintln!("trace find: no traces matched {query:?}");
            }
        }
        Format::Json => println!(
            "{}",
            serde_json::to_string(&matches).context("failed to serialize trace matches")?
        ),
    }
    Ok(())
}

/// Lists distinct trace sessions in the requested format.
pub async fn list_sessions(root: &Path, format: Format) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let mut rows = conn
        .query(
            "SELECT DISTINCT session_id FROM traces ORDER BY session_id",
            (),
        )
        .await?;
    let mut sessions = Vec::new();
    while let Some(row) = rows.next().await? {
        let s: String = row.get(0)?;
        sessions.push(s);
    }
    match format {
        Format::Text => {
            for session in &sessions {
                println!("{session}");
            }
        }
        Format::Json => {
            println!(
                "{}",
                serde_json::to_string(&sessions).context("failed to serialize sessions")?
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn add_trace_roundtrips_into_db() {
        let dir = tempfile::tempdir().unwrap();
        let conn = do_harness_db::connect_and_migrate(dir.path())
            .await
            .unwrap();
        let (task_id, _) = do_harness_db::insert_task_with_event(
            &conn,
            &do_harness_db::NewTask {
                title: "slice",
                method: Some("vertical-event-slice"),
                subtask_index: 0,
                precondition: None,
                parent_id: None,
            },
        )
        .await
        .unwrap();
        drop(conn);
        let opts = TraceOpts {
            task_id: Some(task_id),
            session: "s1",
            command: Some("cargo check"),
            error_diff: Some("E0308"),
            resolution_steps: Some("added lifetime"),
        };

        let id = add_trace(dir.path(), &opts).await.unwrap();

        let conn = do_harness_db::connect_and_migrate(dir.path())
            .await
            .unwrap();
        let traces = do_harness_db::list_traces(&conn, "s1").await.unwrap();
        assert_eq!(traces.len(), 1);
        assert_eq!(traces[0].id, id);
        assert_eq!(traces[0].task_id, Some(task_id));
        assert_eq!(traces[0].command.as_deref(), Some("cargo check"));
        assert_eq!(traces[0].error_diff.as_deref(), Some("E0308"));
        assert_eq!(
            traces[0].resolution_steps.as_deref(),
            Some("added lifetime")
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn add_trace_stores_nullables_when_all_none() {
        let dir = tempfile::tempdir().unwrap();
        let opts = TraceOpts {
            task_id: None,
            session: "s1",
            command: None,
            error_diff: None,
            resolution_steps: None,
        };

        let id = add_trace(dir.path(), &opts).await.unwrap();

        let conn = do_harness_db::connect_and_migrate(dir.path())
            .await
            .unwrap();
        let trace = do_harness_db::get_trace(&conn, id).await.unwrap().unwrap();
        assert_eq!(trace.task_id, None);
        assert_eq!(trace.command, None);
        assert_eq!(trace.error_diff, None);
        assert_eq!(trace.resolution_steps, None);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn list_traces_on_empty_session_lists_nothing() {
        let dir = tempfile::tempdir().unwrap();

        list_traces(dir.path(), "s1", Format::Text).await.unwrap();

        let conn = do_harness_db::connect_and_migrate(dir.path())
            .await
            .unwrap();
        assert_eq!(
            do_harness_db::list_traces(&conn, "s1").await.unwrap().len(),
            0
        );
    }
    #[tokio::test(flavor = "current_thread")]
    async fn find_traces_locates_a_resolution_without_a_session_id() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        add_trace(
            root,
            &TraceOpts {
                task_id: None,
                session: "ses_alpha",
                command: Some("cargo check"),
                error_diff: Some("E0308 mismatched types"),
                resolution_steps: Some("added the missing lifetime parameter"),
            },
        )
        .await
        .unwrap();
        add_trace(
            root,
            &TraceOpts {
                task_id: None,
                session: "ses_beta",
                command: Some("pnpm test"),
                error_diff: Some("ENOENT"),
                resolution_steps: Some("installed the workspace dependencies"),
            },
        )
        .await
        .unwrap();

        let conn = do_harness_db::connect_and_migrate(root).await.unwrap();
        let matches = do_harness_db::find_traces(&conn, "lifetime", None)
            .await
            .unwrap();
        assert_eq!(matches.len(), 1, "{matches:?}");
        assert_eq!(matches[0].field, "resolution_steps");
        assert_eq!(matches[0].trace.session_id, "ses_alpha");
        assert!(
            matches[0].excerpt.contains("lifetime parameter"),
            "{}",
            matches[0].excerpt
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn find_traces_matches_like_metacharacters_literally() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for (session, steps) in [
            ("ses_pct", "reached 100% line coverage"),
            ("ses_other", "reached 100x line coverage"),
            ("ses_snake", "renamed snake_case_helper"),
            ("ses_camel", "renamed snakeXcaseHelper"),
        ] {
            add_trace(
                root,
                &TraceOpts {
                    task_id: None,
                    session,
                    command: None,
                    error_diff: None,
                    resolution_steps: Some(steps),
                },
            )
            .await
            .unwrap();
        }
        let conn = do_harness_db::connect_and_migrate(root).await.unwrap();
        let percent = do_harness_db::find_traces(&conn, "100%", None)
            .await
            .unwrap();
        assert_eq!(percent.len(), 1, "{percent:?}");
        assert_eq!(percent[0].trace.session_id, "ses_pct");
        let underscore = do_harness_db::find_traces(&conn, "snake_case", None)
            .await
            .unwrap();
        assert_eq!(underscore.len(), 1, "{underscore:?}");
        assert_eq!(underscore[0].trace.session_id, "ses_snake");
        let none = do_harness_db::find_traces(&conn, "no such fragment", None)
            .await
            .unwrap();
        assert_eq!(none.len(), 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn find_traces_orders_newest_first_and_reports_each_matching_field() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        add_trace(
            root,
            &TraceOpts {
                task_id: None,
                session: "ses_old",
                command: Some("cargo build"),
                error_diff: None,
                resolution_steps: None,
            },
        )
        .await
        .unwrap();
        // Matches in two fields, so it contributes two rows for one trace.
        add_trace(
            root,
            &TraceOpts {
                task_id: None,
                session: "ses_new",
                command: Some("cargo build --release"),
                error_diff: Some("cargo build failed"),
                resolution_steps: None,
            },
        )
        .await
        .unwrap();

        let conn = do_harness_db::connect_and_migrate(root).await.unwrap();
        let matches = do_harness_db::find_traces(&conn, "cargo build", None)
            .await
            .unwrap();
        let ids: Vec<i64> = matches.iter().map(|found| found.trace.id).collect();
        assert_eq!(ids.len(), 3, "{matches:?}");
        let mut sorted = ids.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(ids, sorted, "newest first: {matches:?}");
        let fields: Vec<&str> = matches
            .iter()
            .filter(|found| found.trace.session_id == "ses_new")
            .map(|found| found.field)
            .collect();
        assert_eq!(fields.len(), 2, "{matches:?}");
        assert!(fields.contains(&"command") && fields.contains(&"error_diff"));

        let limited = do_harness_db::find_traces(&conn, "cargo build", Some(1))
            .await
            .unwrap();
        assert_eq!(limited.len(), 1);
        assert_eq!(limited[0].trace.id, ids[0]);
    }
}
