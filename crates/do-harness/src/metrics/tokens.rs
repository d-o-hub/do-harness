//! `do-harness metrics tokens` — record agent token usage as a metrics
//! event.
//!
//! Port of the retired `scripts/token-usage.py`: reads the `OpenCode` session
//! database **read-only** (`connect_read_only`, so every write fails rather
//! than creating a second writer against a live database), selects one
//! session (or several), prints the report, and writes an AGENTS.md section 6
//! metrics event under `.agents/events/YYYY/MM/DD/` so usage can be compared
//! across sessions later. Cost is deliberately not recorded — these events
//! count tokens, not money.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::CliError;
use crate::report::Format;

/// One selected session and its token counters.
#[derive(Debug, Serialize)]
pub struct SessionUsage {
    /// Session id.
    pub id: String,
    /// Session title when recorded.
    pub title: Option<String>,
    /// Working directory the session ran in.
    pub directory: Option<String>,
    /// Model identifier.
    pub model: Option<String>,
    /// Agent identifier.
    pub agent: Option<String>,
    /// Created timestamp, UTC ISO-8601.
    pub started: Option<String>,
    /// Updated timestamp, UTC ISO-8601.
    pub updated: Option<String>,
    /// Token counters.
    pub usage: Usage,
}

/// Token counters for one session.
///
/// `total` counts input + output only: reasoning is a subset of output and
/// cache reads/writes bill separately, so neither is folded into total.
#[derive(Debug, Default, Serialize)]
pub struct Usage {
    /// Input tokens.
    pub input: i64,
    /// Output tokens.
    pub output: i64,
    /// Reasoning tokens (subset of output).
    pub reasoning: i64,
    /// Cache read tokens.
    pub cache_read: i64,
    /// Cache write tokens.
    pub cache_write: i64,
    /// Input + output.
    pub total: i64,
}

/// The whole report: selected sessions plus summed totals.
#[derive(Debug, Serialize)]
pub struct TokenReport {
    /// Sessions newest first.
    pub sessions: Vec<SessionUsage>,
    /// Summed counters.
    pub totals: Usage,
}

/// Options for one token-usage pass.
#[derive(Debug, Clone)]
pub struct TokenOpts {
    /// `OpenCode` database path (default: `$XDG_DATA_HOME/opencode/opencode.db`).
    pub db: Option<PathBuf>,
    /// Restrict to these session ids (repeatable).
    pub sessions: Vec<String>,
    /// Report every session in the directory, newest first.
    pub all: bool,
    /// Cap the number of sessions (default 1, or 20 with `--all`).
    pub limit: Option<usize>,
    /// Filter sessions by directory instead of the current directory.
    pub directory: Option<String>,
    /// Event file path (default: the dated events directory).
    pub out: Option<PathBuf>,
    /// Print the report only; write no event file.
    pub report_only: bool,
}

/// Default database location: `$XDG_DATA_HOME` or `~/.local/share`.
#[must_use]
pub fn default_db_path() -> PathBuf {
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        if !data_home.is_empty() {
            return PathBuf::from(data_home)
                .join("opencode")
                .join("opencode.db");
        }
    }
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    home.join(".local")
        .join("share")
        .join("opencode")
        .join("opencode.db")
}

/// Runs one token-usage pass.
///
/// # Errors
///
/// Returns [`CliError::Usage`] when the database cannot be opened read-only
/// and [`CliError::Verify`] when no session matched the selection.
pub async fn run(root: &Path, opts: &TokenOpts, format: Format) -> Result<(), CliError> {
    let db = opts.db.clone().unwrap_or_else(default_db_path);
    let conn = do_harness_db::connect_read_only(&db)
        .await
        .map_err(|error| {
            CliError::Usage(anyhow::anyhow!(
                "cannot open {} read-only: {error}",
                db.display()
            ))
        })?;
    let directory = opts.directory.clone().or_else(|| {
        std::env::current_dir()
            .ok()
            .map(|p| p.display().to_string())
    });
    let report = select(&conn, opts, directory.as_deref())
        .await
        .map_err(CliError::Usage)?;
    if report.sessions.is_empty() {
        return Err(CliError::Verify(anyhow::anyhow!(
            "no sessions matched (db={}, sessions={})",
            db.display(),
            opts.sessions.join(",")
        )));
    }
    match format {
        Format::Json => {
            let json = serde_json::to_string_pretty(&report).map_err(|error| {
                CliError::Usage(anyhow::anyhow!(
                    "failed to serialize the token report: {error}"
                ))
            })?;
            println!("{json}");
        }
        Format::Text => print!("{}", render_text(&report)),
    }
    if opts.report_only {
        return Ok(());
    }
    write_event(root, &report, opts.out.as_deref()).map_err(CliError::Usage)?;
    Ok(())
}

/// Session columns read from `session_v2`, newest first.
const SESSION_QUERY: &str = "SELECT id, title, directory, model, agent, \
     tokens_input, tokens_output, tokens_reasoning, tokens_cache_read, tokens_cache_write, \
     time_created, time_updated FROM session_v2 ORDER BY time_updated DESC";

/// A scan of a session table is thousands of rows at most, so the filters run
/// in Rust after the ordered read; no caller input ever reaches the SQL text.
const MAX_SCANNED_ROWS: usize = 100_000;

async fn select(
    conn: &do_harness_db::Connection,
    opts: &TokenOpts,
    directory: Option<&str>,
) -> Result<TokenReport> {
    let mut rows = conn
        .query(SESSION_QUERY, do_harness_db::params::Params::None)
        .await?;
    let mut sessions = Vec::new();
    let limit = opts.limit.unwrap_or(if opts.all { 20 } else { 1 });
    while let Some(row) = rows.next().await? {
        let id: String = row.get(0)?;
        if !opts.sessions.is_empty() {
            if !opts.sessions.iter().any(|wanted| wanted == &id) {
                continue;
            }
        } else if opts.all && directory.is_some() {
            let row_dir: Option<String> = row.get(2)?;
            if row_dir.as_deref() != directory {
                continue;
            }
        }
        sessions.push(row_usage(&row)?);
        if opts.sessions.is_empty() && sessions.len() >= limit {
            break;
        }
        if sessions.len() >= MAX_SCANNED_ROWS {
            break;
        }
    }
    let mut totals = Usage::default();
    for session in &sessions {
        totals.input += session.usage.input;
        totals.output += session.usage.output;
        totals.reasoning += session.usage.reasoning;
        totals.cache_read += session.usage.cache_read;
        totals.cache_write += session.usage.cache_write;
        totals.total += session.usage.total;
    }
    Ok(TokenReport { sessions, totals })
}

fn row_usage(row: &do_harness_db::Row) -> Result<SessionUsage> {
    let input = row.get::<Option<i64>>(5)?.unwrap_or(0);
    let output = row.get::<Option<i64>>(6)?.unwrap_or(0);
    Ok(SessionUsage {
        id: row.get(0)?,
        title: row.get(1)?,
        directory: row.get(2)?,
        model: row.get(3)?,
        agent: row.get(4)?,
        started: iso(row.get::<Option<i64>>(10)?),
        updated: iso(row.get::<Option<i64>>(11)?),
        usage: Usage {
            input,
            output,
            reasoning: row.get::<Option<i64>>(7)?.unwrap_or(0),
            cache_read: row.get::<Option<i64>>(8)?.unwrap_or(0),
            cache_write: row.get::<Option<i64>>(9)?.unwrap_or(0),
            total: input + output,
        },
    })
}

/// UTC ISO-8601 rendering of a millisecond epoch, without a date dependency.
fn iso(ms: Option<i64>) -> Option<String> {
    let ms = ms?;
    let seconds = ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let secs_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let (hour, minute, second) = (
        secs_of_day / 3600,
        (secs_of_day / 60) % 60,
        secs_of_day % 60,
    );
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

/// Howard Hinnant's `civil_from_days`: days since the Unix epoch to a date.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(0);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(0);
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

fn render_text(report: &TokenReport) -> String {
    let mut lines = Vec::new();
    for session in &report.sessions {
        let u = &session.usage;
        lines.push(format!(
            "session {}  ({})",
            session.id,
            session.title.as_deref().unwrap_or("untitled")
        ));
        lines.push(format!(
            "  window   {} .. {}",
            session.started.as_deref().unwrap_or("?"),
            session.updated.as_deref().unwrap_or("?")
        ));
        lines.push(format!(
            "  model    {}  agent {}",
            session.model.as_deref().unwrap_or("?"),
            session.agent.as_deref().unwrap_or("?")
        ));
        lines.push(format!(
            "  tokens   in={} out={} reasoning={} cache_read={} cache_write={}",
            u.input, u.output, u.reasoning, u.cache_read, u.cache_write
        ));
        lines.push(format!("  total    {} billable input+output", u.total));
    }
    let t = &report.totals;
    lines.push(format!(
        "TOTAL       in={} out={} reasoning={} cache_read={} cache_write={} total={}",
        t.input, t.output, t.reasoning, t.cache_read, t.cache_write, t.total
    ));
    lines.push(String::new());
    lines.join("\n")
}

/// The persisted event payload (AGENTS.md section 6 metrics event).
#[derive(Debug, Serialize)]
struct TokenEvent<'a> {
    date: String,
    kind: &'static str,
    title: String,
    source: &'static str,
    usage: &'a TokenReport,
    notes: &'static str,
}

fn write_event(root: &Path, report: &TokenReport, out: Option<&Path>) -> Result<()> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .context("clock before the epoch")?;
    let (year, month, day) = civil_from_days(i64::try_from(now.as_secs())? / 86_400);
    let secs_of_day = i64::try_from(now.as_secs())? % 86_400;
    let stamp = format!(
        "{:02}{:02}{:02}",
        secs_of_day / 3600,
        (secs_of_day / 60) % 60,
        secs_of_day % 60
    );
    let path = out.map_or_else(
        || {
            root.join(".agents")
                .join("events")
                .join(format!("{year}"))
                .join(format!("{month:02}"))
                .join(format!("{day:02}"))
                .join(format!("token-usage-{stamp}.json"))
        },
        Path::to_path_buf,
    );
    let single = report
        .sessions
        .first()
        .filter(|_| report.sessions.len() == 1);
    let event = TokenEvent {
        date: format!("{year:04}-{month:02}-{day:02}"),
        kind: "metrics",
        title: single.map_or_else(
            || "Agent token usage".to_owned(),
            |session| {
                format!(
                    "Agent token usage: {}",
                    session.title.as_deref().unwrap_or("untitled")
                )
            },
        ),
        source: "do-harness metrics tokens (OpenCode session_v2 counters, read-only)",
        usage: report,
        notes: "total is input+output only; reasoning is a subset of output and cache \
                reads/writes bill separately, so neither is folded into total.",
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(&event)?)
        .with_context(|| format!("failed to write {}", path.display()))?;
    eprintln!("metrics tokens: wrote {}", path.display());
    Ok(())
}

#[cfg(test)]
#[path = "tokens_tests.rs"]
mod tests;
