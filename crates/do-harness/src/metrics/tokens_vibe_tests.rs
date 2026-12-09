//! Proofs for the `Vibe` source: the summary walk, the selection rules, the
//! cache-semantics mapping, and the refusal when the store is not a store.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::metrics::tokens::TokenSource;
use crate::metrics::tokens_event::write_event;

fn write_session(store: &Path, id: &str, input: i64, output: i64, cached: i64, updated: i64) {
    let dir = store.join("unified").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let body = format!(
        r#"{{"summary_version":1,"entry":{{"session_id":"{id}","session":{{"id":"{id}","title":"t-{id}","createdAt":1000,"updatedAt":{updated},"tokenUsage":{{"inputTokens":{input},"outputTokens":{output},"totalTokens":{},"cachedInputTokens":{cached}}},"status":{{"type":"idle"}}}},"metadata":{{"cwd":"/w","active_model":"m","agent_name":"a"}}}}}}"#,
        input + output
    );
    std::fs::write(dir.join("listing-summary.json"), body).unwrap();
}

fn write_session_in(
    store: &Path,
    id: &str,
    input: i64,
    output: i64,
    cached: i64,
    updated: i64,
    cwd: &str,
) {
    let dir = store.join("unified").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let body = format!(
        r#"{{"summary_version":1,"entry":{{"session_id":"{id}","session":{{"id":"{id}","title":"t-{id}","createdAt":1000,"updatedAt":{updated},"tokenUsage":{{"inputTokens":{input},"outputTokens":{output},"totalTokens":{},"cachedInputTokens":{cached}}},"status":{{"type":"idle"}}}},"metadata":{{"cwd":"{cwd}","active_model":"m","agent_name":"a"}}}}}}"#,
        input + output
    );
    std::fs::write(dir.join("listing-summary.json"), body).unwrap();
}

fn opts(store: &Path, sessions: Vec<String>, all: bool, limit: Option<usize>) -> TokenOpts {
    TokenOpts {
        source: TokenSource::Vibe,
        store: Some(store.to_path_buf()),
        sessions,
        all,
        limit,
        directory: None,
        out: None,
        report_only: true,
    }
}

#[test]
fn the_default_store_lives_under_the_vibe_home() {
    let path = default_store();
    let text = path.display().to_string().replace('\\', "/");
    assert!(text.ends_with("logs/session"), "{text}");
}

#[test]
fn the_newest_session_is_selected_and_cached_input_stays_inside_input() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), "new", 1000, 100, 800, 5_000);
    write_session(dir.path(), "old", 3000, 30, 0, 1_000);
    let report = select(dir.path(), &opts(dir.path(), vec![], false, None), None).unwrap();
    assert_eq!(report.source, "vibe");
    assert_eq!(report.sessions.len(), 1);
    let newest = &report.sessions[0];
    assert_eq!(newest.id, "new");
    assert_eq!(newest.usage.total, 1100, "total is input+output");
    assert_eq!(
        newest.usage.cache_read, 800,
        "cached input is informational"
    );
    assert_eq!(
        newest.usage.reasoning, 0,
        "Vibe reports no reasoning column"
    );
    assert_eq!(newest.updated.as_deref(), Some("1970-01-01T00:00:05Z"));
}

#[test]
fn all_sessions_are_summed_newest_first_and_respect_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), "new", 1000, 100, 0, 5_000);
    write_session(dir.path(), "mid", 10, 1, 0, 3_000);
    write_session(dir.path(), "old", 3000, 30, 0, 1_000);
    let report = select(dir.path(), &opts(dir.path(), vec![], true, Some(2)), None).unwrap();
    assert_eq!(
        report
            .sessions
            .iter()
            .map(|session| session.id.as_str())
            .collect::<Vec<_>>(),
        vec!["new", "mid"]
    );
    assert_eq!(report.totals.total, 1111);
}

#[test]
fn an_explicit_session_id_selects_it_whatever_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), "new", 1000, 100, 0, 5_000);
    write_session(dir.path(), "old", 3000, 30, 0, 1_000);
    let report = select(
        dir.path(),
        &opts(dir.path(), vec!["old".to_owned()], false, Some(1)),
        None,
    )
    .unwrap();
    assert_eq!(report.sessions.len(), 1);
    assert_eq!(report.sessions[0].id, "old");
}

#[test]
fn a_session_that_never_spent_a_token_is_not_reported() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), "fresh", 0, 0, 0, 5_000);
    let report = select(dir.path(), &opts(dir.path(), vec![], false, None), None).unwrap();
    assert!(report.sessions.is_empty());
}

#[test]
fn a_store_without_unified_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let error = select(dir.path(), &opts(dir.path(), vec![], false, None), None).unwrap_err();
    assert!(
        format!("{error:#}").contains("listing-summary.json"),
        "{error:#}"
    );
}

#[test]
fn the_event_records_the_vibe_provenance_and_the_cache_warning() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), "new", 1000, 100, 800, 5_000);
    let report = select(dir.path(), &opts(dir.path(), vec![], false, None), None).unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let out = root.join("event.json");
    write_event(&root, &report, Some(&out), TokenSource::Vibe).unwrap();
    let body = std::fs::read_to_string(&out).unwrap();
    assert!(
        body.contains("listing-summary.json counters, read-only"),
        "{body}"
    );
    assert!(body.contains("compare total across CLIs"), "{body}");
    assert!(body.contains("\"source\": \"vibe\""), "{body}");
}

#[test]
fn a_directory_scopes_the_implicit_selection_without_all() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path();
    write_session_in(store, "ses_a", 100, 10, 1, 1_000, "/work/a");
    write_session_in(store, "ses_b", 200, 20, 2, 5_000, "/work/b");
    let report = select(store, &opts(store, vec![], false, None), Some("/work/a")).unwrap();
    assert_eq!(report.sessions.len(), 1);
    assert_eq!(
        report.sessions[0].id, "ses_a",
        "the globally newest session belongs to another directory and must not win"
    );
}

#[test]
fn an_unknown_session_id_is_named_and_fails() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path();
    write_session(store, "ses_a", 100, 10, 1, 1_000);
    let error = select(
        store,
        &opts(
            store,
            vec!["ses_a".to_owned(), "ses_missing".to_owned()],
            false,
            None,
        ),
        None,
    )
    .expect_err("a requested session that does not exist must fail");
    assert!(
        error
            .to_string()
            .contains("requested session(s) not found: ses_missing"),
        "{error}"
    );
}
