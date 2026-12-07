//! Proofs that a metrics event is never lost, replaced, or left half-written
//! (#731).
//!
//! The clock is pinned so a same-second collision is deterministic: the case
//! that used to destroy an event is exactly the one a real clock only reaches
//! by accident.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::*;
use crate::metrics::tokens::{SessionUsage, TokenReport, TokenSource, Usage};

/// A fixed instant: 2026-07-17T19:04:32Z.
fn pinned_clock() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_784_319_872)
}

/// One-session report for `id`.
fn report(id: &str) -> TokenReport {
    TokenReport {
        source: "opencode",
        sessions: vec![SessionUsage {
            id: id.to_owned(),
            title: Some(format!("session {id}")),
            directory: None,
            model: None,
            agent: None,
            started: None,
            updated: None,
            usage: Usage {
                input: 10,
                output: 5,
                reasoning: 1,
                cache_read: 2,
                cache_write: 0,
                total: 15,
            },
        }],
        totals: Usage {
            input: 10,
            output: 5,
            reasoning: 1,
            cache_read: 2,
            cache_write: 0,
            total: 15,
        },
    }
}

/// Every JSON event under `root`, sorted for a stable assertion.
fn events(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut queue = vec![root.join(".agents").join("events")];
    while let Some(dir) = queue.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                queue.push(path);
            } else if path.extension().is_some_and(|ext| ext == "json") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn two_recordings_in_one_second_both_survive() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root).unwrap();

    let first = write_event_at(
        root,
        &report("ses_first"),
        None,
        TokenSource::Opencode,
        pinned_clock(),
    )
    .unwrap();
    let second = write_event_at(
        root,
        &report("ses_second"),
        None,
        TokenSource::Opencode,
        pinned_clock(),
    )
    .unwrap();

    assert_ne!(
        first, second,
        "a same-second recording must not reuse the first path"
    );
    assert!(first.exists() && second.exists());
    let body = |path: &Path| std::fs::read_to_string(path).unwrap();
    let first_body = body(&first);
    let second_body = body(&second);
    assert!(
        first_body.contains("ses_first") && !first_body.contains("ses_second"),
        "{first_body}"
    );
    assert!(
        second_body.contains("ses_second") && !second_body.contains("ses_first"),
        "{second_body}"
    );
    for text in [&first_body, &second_body] {
        let parsed: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(parsed["kind"], "metrics");
    }
    assert_eq!(events(root).len(), 2);
}

#[test]
fn concurrent_writers_keep_every_event() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root).unwrap();

    let ids = ["ses_a", "ses_b", "ses_c", "ses_d", "ses_e", "ses_f"];
    let paths = std::thread::scope(|scope| {
        let handles: Vec<_> = ids
            .iter()
            .map(|id| {
                let root = root.to_path_buf();
                scope.spawn(move || {
                    write_event_at(
                        &root,
                        &report(id),
                        None,
                        TokenSource::Opencode,
                        pinned_clock(),
                    )
                    .unwrap()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<PathBuf>>()
    });

    let mut unique = paths.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "every writer owns its own event");

    let stored = events(root);
    assert_eq!(stored.len(), ids.len(), "no writer replaced another");
    let mut seen = Vec::new();
    for path in stored {
        let text = std::fs::read_to_string(&path).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
        seen.push(
            parsed["usage"]["sessions"][0]["id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    seen.sort();
    let mut expected: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
    expected.sort();
    assert_eq!(seen, expected);
}

#[test]
fn an_explicit_path_keeps_the_caller_contract() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let out = root.join("reports").join("event.json");

    let written = write_event_at(
        root,
        &report("ses_first"),
        Some(&out),
        TokenSource::Opencode,
        pinned_clock(),
    )
    .unwrap();
    assert_eq!(written, out, "an explicit --out is honoured verbatim");

    // `--out` names the file the caller asked for, so a second recording
    // replaces it; the default path is what must never collide.
    let second = write_event_at(
        root,
        &report("ses_second"),
        Some(&out),
        TokenSource::Opencode,
        pinned_clock(),
    )
    .unwrap();
    assert_eq!(second, out);
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("ses_second"));
    assert!(
        events(root).is_empty(),
        "an explicit path must not create the default event directory"
    );
}

#[test]
fn a_failed_write_is_an_error_with_no_partial_event() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let blocker = root.join("blocked");
    std::fs::write(&blocker, b"not a directory").unwrap();

    let error = write_event_at(
        root,
        &report("ses_first"),
        Some(&blocker.join("event.json")),
        TokenSource::Opencode,
        pinned_clock(),
    )
    .expect_err("writing through a file must fail");
    assert!(
        format!("{error:#}").contains("failed to create"),
        "{error:#}"
    );
    assert!(events(root).is_empty(), "no event may be left behind");
}
