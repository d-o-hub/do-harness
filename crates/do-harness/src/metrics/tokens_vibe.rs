//! The `Vibe` half of `do-harness metrics tokens`.
//!
//! `Vibe` keeps no database: each session is a directory under
//! `<store>/unified/<uuid>/` and its counters live in `listing-summary.json`
//! (`entry.session.tokenUsage`), a file the CLI maintains for its own session
//! list. The reader opens nothing for writing — it only reads those summary
//! files — so it can run against a live session without a second writer.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::tokens::{SessionUsage, TokenOpts, TokenReport, Usage, iso};

/// Default `Vibe` session store: `$VIBE_HOME/logs/session`, else
/// `~/.vibe/logs/session`.
#[must_use]
pub fn default_store() -> PathBuf {
    if let Some(home) = std::env::var_os("VIBE_HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join("logs").join("session");
        }
    }
    let user = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    user.join(".vibe").join("logs").join("session")
}

/// The persisted session-list entry. Unknown fields are tolerated: the file
/// belongs to another tool and grows fields without notice.
#[derive(Debug, Deserialize)]
struct ListingSummary {
    entry: Entry,
}

#[derive(Debug, Deserialize)]
struct Entry {
    session: VibeSession,
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Debug, Deserialize)]
struct VibeSession {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(rename = "createdAt", default)]
    created_at: Option<i64>,
    #[serde(rename = "updatedAt", default)]
    updated_at: Option<i64>,
    #[serde(rename = "tokenUsage", default)]
    token_usage: TokenCounters,
}

/// `Vibe`'s per-session counters.
///
/// `cachedInputTokens` is a *subset* of `inputTokens` (the CLI reports cache
/// hits inside the prompt count), unlike `OpenCode`, whose cache-read column is
/// additional prompt tokens. The report keeps the two apart so a cross-CLI
/// comparison rests on `total`, which means the same thing on both sides.
#[derive(Debug, Default, Deserialize)]
struct TokenCounters {
    #[serde(rename = "inputTokens", default)]
    input: i64,
    #[serde(rename = "outputTokens", default)]
    output: i64,
    #[serde(rename = "cachedInputTokens", default)]
    cached_input: i64,
}

#[derive(Debug, Default, Deserialize)]
struct Metadata {
    #[serde(default)]
    cwd: Option<String>,
    #[serde(rename = "origin_cwd", default)]
    origin_cwd: Option<String>,
    #[serde(rename = "active_model", default)]
    active_model: Option<String>,
    #[serde(rename = "agent_name", default)]
    agent_name: Option<String>,
}

/// Reads every readable session summary under `store`, newest first.
///
/// # Errors
///
/// Fails closed when `store` holds no `unified/` directory, so a mistyped path
/// can never be reported as "zero tokens".
pub fn select(store: &Path, opts: &TokenOpts, directory: Option<&str>) -> Result<TokenReport> {
    let unified = store.join("unified");
    let listing = std::fs::read_dir(&unified).with_context(|| {
        format!(
            "cannot read Vibe sessions from {} (expected <store>/unified/<session>/listing-summary.json)",
            unified.display()
        )
    })?;
    let mut sessions = Vec::new();
    for entry in listing {
        let dir = entry?.path();
        if !dir.is_dir() {
            continue;
        }
        match read_summary(&dir.join("listing-summary.json")) {
            Ok(Some(usage)) => sessions.push(usage),
            // No summary yet, or a session that never spent a token: absent
            // from the report by design, never an error.
            Ok(None) => {}
            Err(error) => {
                eprintln!("metrics tokens: skipping unreadable session summary: {error:#}");
            }
        }
    }
    sessions.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.id.cmp(&b.id)));
    let limit = opts.limit.unwrap_or(if opts.all { 20 } else { 1 });
    let mut found = std::collections::BTreeSet::new();
    let selected: Vec<SessionUsage> = sessions
        .into_iter()
        .filter(|session| {
            if !opts.sessions.is_empty() {
                let wanted = opts.sessions.iter().any(|wanted| wanted == &session.id);
                if wanted {
                    found.insert(session.id.clone());
                }
                return wanted;
            }
            super::tokens::matches_directory(session.directory.as_deref(), directory)
        })
        .take(if opts.sessions.is_empty() {
            limit
        } else {
            usize::MAX
        })
        .collect();
    let missing = super::tokens::missing_sessions(&opts.sessions, &found);
    if !missing.is_empty() {
        bail!("requested session(s) not found: {}", missing.join(", "));
    }
    let mut totals = Usage::default();
    for session in &selected {
        totals.input += session.usage.input;
        totals.output += session.usage.output;
        totals.reasoning += session.usage.reasoning;
        totals.cache_read += session.usage.cache_read;
        totals.cache_write += session.usage.cache_write;
        totals.total += session.usage.total;
    }
    Ok(TokenReport {
        source: super::tokens::TokenSource::Vibe.as_str(),
        sessions: selected,
        totals,
    })
}

/// Reads one summary, reporting `Ok(None)` for a file that is absent or that
/// holds no token counters yet (a session that never made a request).
fn read_summary(path: &Path) -> Result<Option<SessionUsage>> {
    let body = match std::fs::read_to_string(path) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
    };
    let summary: ListingSummary =
        serde_json::from_str(&body).with_context(|| format!("cannot parse {}", path.display()))?;
    let session = summary.entry.session;
    let metadata = summary.entry.metadata;
    let counters = session.token_usage;
    if counters.input == 0 && counters.output == 0 {
        return Ok(None);
    }
    let directory = metadata.cwd.or(metadata.origin_cwd);
    Ok(Some(SessionUsage {
        id: session.id,
        title: session.title,
        directory,
        model: metadata.active_model,
        agent: metadata.agent_name,
        started: iso(session.created_at),
        updated: iso(session.updated_at),
        usage: Usage {
            input: counters.input,
            output: counters.output,
            reasoning: 0,
            cache_read: counters.cached_input,
            cache_write: 0,
            total: counters.input + counters.output,
        },
    }))
}

#[cfg(test)]
#[path = "tokens_vibe_tests.rs"]
mod tests;
