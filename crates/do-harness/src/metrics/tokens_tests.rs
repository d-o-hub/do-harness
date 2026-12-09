//! Proofs for `metrics tokens`: the UTC date math, the read-only selection,
//! and the refusal when nothing matched.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn civil_dates_match_known_epochs() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    assert_eq!(civil_from_days(20_651), (2026, 7, 17));
    assert_eq!(iso(Some(0)).as_deref(), Some("1970-01-01T00:00:00Z"));
    assert_eq!(
        iso(Some(1_700_000_000_000)).as_deref(),
        Some("2023-11-14T22:13:20Z")
    );
    assert_eq!(iso(None), None);
}

#[test]
fn the_default_db_lives_under_the_data_home() {
    let path = default_db_path();
    assert!(path.ends_with("opencode/opencode.db") || path.ends_with("opencode\\opencode.db"));
}

async fn scratch_opencode_db(dir: &Path) -> PathBuf {
    let db = dir.join("opencode.db");
    let conn = do_harness_db::connect(&db).await.unwrap();
    conn.execute(
        "CREATE TABLE session_v2 (id TEXT, title TEXT, directory TEXT, model TEXT, agent TEXT, \
         tokens_input INTEGER, tokens_output INTEGER, tokens_reasoning INTEGER, \
         tokens_cache_read INTEGER, tokens_cache_write INTEGER, \
         time_created INTEGER, time_updated INTEGER)",
        do_harness_db::params::Params::None,
    )
    .await
    .unwrap();
    for (id, tokens) in [("ses_a", 100), ("ses_b", 200), ("ses_c", 40)] {
        conn.execute(
            &format!(
                "INSERT INTO session_v2 VALUES ('{id}', 't', 'd', 'm', 'a', {tokens}, 10, 5, 1, 2, 1000, 2000)"
            ),
            do_harness_db::params::Params::None,
        )
        .await
        .unwrap();
    }
    drop(conn);
    db
}

fn opts(db: PathBuf, sessions: Vec<String>, all: bool, limit: Option<usize>) -> TokenOpts {
    TokenOpts {
        source: TokenSource::Opencode,
        store: Some(db),
        sessions,
        all,
        limit,
        directory: Some("d".to_owned()),
        out: None,
        report_only: true,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_latest_session_is_selected_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_opencode_db(dir.path()).await;
    let conn = do_harness_db::connect_read_only(&db).await.unwrap();
    let report = select(&conn, &opts(db, vec![], false, None), Some("d"))
        .await
        .unwrap();
    assert_eq!(report.sessions.len(), 1);
    assert_eq!(report.sessions[0].id, "ses_a");
    assert_eq!(report.sessions[0].usage.total, 110);
}

#[tokio::test(flavor = "current_thread")]
async fn all_sessions_respect_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_opencode_db(dir.path()).await;
    let conn = do_harness_db::connect_read_only(&db).await.unwrap();
    let report = select(&conn, &opts(db, vec![], true, Some(2)), Some("d"))
        .await
        .unwrap();
    assert_eq!(report.sessions.len(), 2);
    assert_eq!(report.totals.total, 320);
}

#[tokio::test(flavor = "current_thread")]
async fn an_unknown_session_id_is_named_and_fails() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_opencode_db(dir.path()).await;
    let conn = do_harness_db::connect_read_only(&db).await.unwrap();
    let error = select(
        &conn,
        &opts(db, vec!["ses_x".to_owned()], false, None),
        None,
    )
    .await
    .expect_err("a requested session that does not exist must fail");
    let message = error.to_string();
    assert!(
        message.contains("requested session(s) not found: ses_x"),
        "the diagnostic names the missing id: {message}"
    );
}

/// Two directories where the newest session is outside the requested one.
async fn scratch_two_directory_db(dir: &Path) -> PathBuf {
    let db = dir.join("opencode.db");
    let conn = do_harness_db::connect(&db).await.unwrap();
    conn.execute(
        "CREATE TABLE session_v2 (id TEXT, title TEXT, directory TEXT, model TEXT, agent TEXT, \
         tokens_input INTEGER, tokens_output INTEGER, tokens_reasoning INTEGER, \
         tokens_cache_read INTEGER, tokens_cache_write INTEGER, \
         time_created INTEGER, time_updated INTEGER)",
        do_harness_db::params::Params::None,
    )
    .await
    .unwrap();
    for (id, directory, tokens, updated) in [
        ("ses_a", "/work/a", 100, 1_000),
        ("ses_b", "/work/b", 200, 5_000),
    ] {
        conn.execute(
            &format!(
                "INSERT INTO session_v2 VALUES ('{id}', 't', '{directory}', 'm', 'a', {tokens}, 10, 5, 1, 2, 1000, {updated})"
            ),
            do_harness_db::params::Params::None,
        )
        .await
        .unwrap();
    }
    drop(conn);
    db
}

#[tokio::test(flavor = "current_thread")]
async fn a_directory_scopes_the_implicit_selection_without_all() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_two_directory_db(dir.path()).await;
    let conn = do_harness_db::connect_read_only(&db).await.unwrap();
    let report = select(&conn, &opts(db, vec![], false, None), Some("/work/a"))
        .await
        .unwrap();
    assert_eq!(
        report.sessions.len(),
        1,
        "the implicit selection stays inside the directory"
    );
    assert_eq!(
        report.sessions[0].id, "ses_a",
        "the newest session globally lives in another directory and must not win"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn all_with_a_directory_limits_within_that_directory() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_two_directory_db(dir.path()).await;
    let conn = do_harness_db::connect_read_only(&db).await.unwrap();
    let report = select(
        &conn,
        &opts(db.clone(), vec![], true, Some(1)),
        Some("/work/b"),
    )
    .await
    .unwrap();
    assert_eq!(report.sessions.len(), 1);
    assert_eq!(report.sessions[0].id, "ses_b");

    let none = select(&conn, &opts(db, vec![], true, None), Some("/work/empty"))
        .await
        .unwrap();
    assert!(
        none.sessions.is_empty(),
        "a directory with no sessions selects nothing; run() turns that into the diagnostic"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn duplicate_ids_are_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_opencode_db(dir.path()).await;
    let conn = do_harness_db::connect_read_only(&db).await.unwrap();
    let report = select(
        &conn,
        &opts(
            db,
            vec!["ses_a".to_owned(), "ses_a".to_owned()],
            false,
            None,
        ),
        None,
    )
    .await
    .unwrap();
    assert_eq!(report.sessions.len(), 1);
    assert_eq!(report.totals.total, 110, "the total is not double counted");
}

#[tokio::test(flavor = "current_thread")]
async fn a_missing_explicit_id_writes_no_event() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_opencode_db(dir.path()).await;
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let mut options = opts(
        db,
        vec!["ses_a".to_owned(), "ses_missing".to_owned()],
        false,
        None,
    );
    options.report_only = false;
    let error = run(&root, &options, crate::report::Format::Json)
        .await
        .expect_err("a partial selection must fail before any event is written");
    assert!(
        error
            .to_string()
            .contains("requested session(s) not found: ses_missing"),
        "{error}"
    );
    assert!(
        !root.join(".agents").join("events").exists(),
        "no partial event is persisted"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn the_report_writes_a_dated_event_file() {
    let dir = tempfile::tempdir().unwrap();
    let db = scratch_opencode_db(dir.path()).await;
    let report = select(
        &do_harness_db::connect_read_only(&db).await.unwrap(),
        &opts(db, vec![], false, None),
        Some("d"),
    )
    .await
    .unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    write_event(&root, &report, None, TokenSource::Opencode).unwrap();
    let events = root.join(".agents").join("events");
    let mut found = 0;
    let mut queue = vec![events];
    while let Some(dir) = queue.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                queue.push(path);
            } else if path.extension().is_some_and(|ext| ext == "json") {
                found += 1;
                let body = std::fs::read_to_string(&path).unwrap();
                assert!(body.contains("\"kind\": \"metrics\""));
            }
        }
    }
    assert_eq!(found, 1);
}

#[test]
fn the_text_report_names_every_session_and_the_totals() {
    let report = TokenReport {
        source: "opencode",
        sessions: vec![SessionUsage {
            id: "ses_a".to_owned(),
            title: Some("t".to_owned()),
            directory: Some("d".to_owned()),
            model: Some("m".to_owned()),
            agent: Some("a".to_owned()),
            started: Some("1970-01-01T00:00:00Z".to_owned()),
            updated: Some("1970-01-01T00:00:02Z".to_owned()),
            usage: Usage {
                input: 100,
                output: 10,
                reasoning: 5,
                cache_read: 1,
                cache_write: 2,
                total: 110,
            },
        }],
        totals: Usage {
            input: 100,
            output: 10,
            reasoning: 5,
            cache_read: 1,
            cache_write: 2,
            total: 110,
        },
    };
    let text = render_text(&report);
    assert!(text.contains("session ses_a"));
    assert!(text.contains("TOTAL"));
    assert!(text.contains("total=110"));
}
