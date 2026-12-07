//! The persisted `metrics tokens` event: one file per recording, and a
//! concurrent writer never replaces another's evidence (#731).
//!
//! Two invocations that finish in the same second used to compute the same
//! `token-usage-HHMMSS.json` path, and `std::fs::write` replaced the earlier
//! event with the later one — one measurement silently vanished while both
//! processes reported success. A default path is therefore *allocated*, not
//! formatted: the writer creates the file with `create_new`, which fails
//! atomically when another writer already owns the name, and a bounded `-N`
//! suffix resolves the collision. Raising the clock precision alone would not
//! help, because two writers can always start within the same instant.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};
use serde::Serialize;

use super::tokens::{TokenReport, TokenSource, civil_from_days};

/// How many same-second names one invocation tries before it gives up.
const MAX_EVENT_COLLISIONS: u32 = 100;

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

/// Writes one metrics event for `report`, returning the path it landed at.
pub(super) fn write_event(
    root: &Path,
    report: &TokenReport,
    out: Option<&Path>,
    source: TokenSource,
) -> Result<PathBuf> {
    write_event_at(root, report, out, source, SystemTime::now())
}

/// Writes one metrics event dated by `now`.
///
/// The clock is a parameter so a same-second collision is testable without
/// racing the real clock.
pub(super) fn write_event_at(
    root: &Path,
    report: &TokenReport,
    out: Option<&Path>,
    source: TokenSource,
    now: SystemTime,
) -> Result<PathBuf> {
    let elapsed = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .context("clock before the epoch")?;
    let (year, month, day) = civil_from_days(i64::try_from(elapsed.as_secs())? / 86_400);
    let secs_of_day = i64::try_from(elapsed.as_secs())? % 86_400;
    let stamp = format!(
        "{:02}{:02}{:02}",
        secs_of_day / 3600,
        (secs_of_day / 60) % 60,
        secs_of_day % 60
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
        source: source.event_source(),
        usage: report,
        notes: source.notes(),
    };
    // Serialize before touching the filesystem: a payload that cannot render
    // must not leave a half-written event behind.
    let payload =
        serde_json::to_string_pretty(&event).context("failed to serialize the metrics event")?;
    let path = if let Some(path) = out {
        if let Some(parent) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        std::fs::write(path, &payload)
            .with_context(|| format!("failed to write {}", path.display()))?;
        path.to_path_buf()
    } else {
        let dir = root
            .join(".agents")
            .join("events")
            .join(format!("{year}"))
            .join(format!("{month:02}"))
            .join(format!("{day:02}"));
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("failed to create {}", dir.display()))?;
        allocate(&dir, &stamp, &payload)?
    };
    eprintln!("metrics tokens: wrote {}", path.display());
    Ok(path)
}

/// Creates the first free `token-usage-<stamp>[-N].json` in `dir`.
fn allocate(dir: &Path, stamp: &str, payload: &str) -> Result<PathBuf> {
    for attempt in 0..MAX_EVENT_COLLISIONS {
        let name = if attempt == 0 {
            format!("token-usage-{stamp}.json")
        } else {
            format!("token-usage-{stamp}-{attempt}.json")
        };
        let candidate = dir.join(name);
        match create_exclusive(&candidate, payload) {
            // Another writer owns this name; try the next suffix.
            Ok(false) => {}
            Ok(true) => return Ok(candidate),
            Err(error) => {
                return Err(anyhow::Error::new(error)
                    .context(format!("failed to write {}", candidate.display())));
            }
        }
    }
    anyhow::bail!(
        "failed to allocate a metrics event in {} after {MAX_EVENT_COLLISIONS} same-second attempts",
        dir.display()
    )
}

/// Writes `contents` only when `path` does not exist yet.
///
/// `Ok(false)` means another writer owns the name, which is a collision to
/// resolve rather than an error. A failed write removes the partial file so a
/// reader can never pick up truncated JSON.
fn create_exclusive(path: &Path, contents: &str) -> std::io::Result<bool> {
    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(error),
    };
    if let Err(error) = file
        .write_all(contents.as_bytes())
        .and_then(|()| file.flush())
    {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(true)
}

#[cfg(test)]
#[path = "tokens_event_tests.rs"]
mod tests;
