#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

pub(super) fn connect() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(crate::root::db_path(dir.path()).parent().unwrap()).unwrap();
    dir
}

pub(super) async fn open(dir: &tempfile::TempDir) -> Connection {
    crate::migrate::connect_and_migrate(dir.path())
        .await
        .unwrap()
}

/// The three eval tables are written in one transaction, so the latest-per-skill
/// row, the history row, and the dimension rows always describe the same run.
#[tokio::test(flavor = "current_thread")]
async fn record_eval_run_writes_all_three_tables() {
    let dir = connect();
    let conn = open(&dir).await;

    let run_id = record_eval_run(
        &conn,
        &crate::repo_skill_eval::NewSkillEval {
            skill_name: "harness",
            prompt: Some("p"),
            expected_outcome: Some("o"),
            pass_rate: Some(1.0),
        },
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 4,
            passed: 4,
            pass_rate: Some(1.0),
            without_pass_rate: Some(0.5),
            skill_words: Some(120),
            walk_secs: Some(2.0),
            identity: None,
        },
        &[NewSkillEvalDimRate {
            dim: "correctness",
            graded: 2,
            passed: 2,
            without_passed: Some(1),
        }],
    )
    .await
    .unwrap();

    let latest = crate::repo_skill_eval::list_skill_evals(&conn, "harness")
        .await
        .unwrap();
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0].pass_rate, Some(1.0));

    let runs = list_skill_eval_runs(&conn, "harness").await.unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].id, run_id);

    let dims = dim_rates_for_run(&conn, run_id).await.unwrap();
    assert_eq!(dims.len(), 1);
    assert_eq!(dims[0].dim, "correctness");
}

#[tokio::test(flavor = "current_thread")]
async fn eval_runs_append_and_list_in_order() {
    let dir = connect();
    let conn = open(&dir).await;
    insert_skill_eval_run(
        &conn,
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 4,
            passed: 3,
            pass_rate: Some(0.75),
            without_pass_rate: None,
            skill_words: None,
            walk_secs: None,
            identity: None,
        },
    )
    .await
    .unwrap();
    insert_skill_eval_run(
        &conn,
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 4,
            passed: 4,
            pass_rate: Some(1.0),
            without_pass_rate: Some(0.5),
            skill_words: Some(754),
            walk_secs: Some(3.25),
            identity: None,
        },
    )
    .await
    .unwrap();

    let runs = list_skill_eval_runs(&conn, "harness").await.unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].passed, 3);
    assert_eq!(runs[1].passed, 4);
    assert_eq!(list_skill_eval_runs(&conn, "other").await.unwrap().len(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn skill_bar_never_lowers() {
    let dir = connect();
    let conn = open(&dir).await;
    assert!(
        get_skill_bar(&conn, "harness", EvalMode::Deterministic)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        raise_skill_bar(&conn, "harness", EvalMode::Deterministic, 0.9)
            .await
            .unwrap()
    );
    assert_eq!(
        get_skill_bar(&conn, "harness", EvalMode::Deterministic)
            .await
            .unwrap(),
        Some(0.9)
    );
    // A lower floor is refused; the stored bar stays at 0.95 after a raise.
    assert!(
        !raise_skill_bar(&conn, "harness", EvalMode::Deterministic, 0.5)
            .await
            .unwrap()
    );
    assert_eq!(
        get_skill_bar(&conn, "harness", EvalMode::Deterministic)
            .await
            .unwrap(),
        Some(0.9)
    );
    assert!(
        raise_skill_bar(&conn, "harness", EvalMode::Deterministic, 0.95)
            .await
            .unwrap()
    );
    assert_eq!(
        get_skill_bar(&conn, "harness", EvalMode::Deterministic)
            .await
            .unwrap(),
        Some(0.95)
    );
}

#[tokio::test(flavor = "current_thread")]
async fn grader_baseline_upserts_per_skill() {
    let dir = connect();
    let conn = open(&dir).await;
    assert!(
        get_grader_baseline(&conn, "harness")
            .await
            .unwrap()
            .is_none()
    );
    bless_grader_baseline(
        &conn,
        "harness",
        "aaa",
        "bbb",
        "approver@example.test",
        None,
    )
    .await
    .unwrap();
    bless_grader_baseline(
        &conn,
        "harness",
        "ccc",
        "ddd",
        "approver@example.test",
        None,
    )
    .await
    .unwrap();
    let baseline = get_grader_baseline(&conn, "harness")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(baseline.walkthrough_sha, "ccc");
    assert_eq!(baseline.specs_sha, "ddd");

    // Latest-wins baseline, append-only history: both blesses remain.
    let history = list_grader_blesses(&conn, "harness").await.unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].walkthrough_sha, "aaa");
    assert_eq!(history[1].walkthrough_sha, "ccc");
    assert_eq!(history[1].approver, "approver@example.test");
}

#[tokio::test(flavor = "current_thread")]
async fn max_pass_rate_tracks_history() {
    let dir = connect();
    let conn = open(&dir).await;
    assert_eq!(max_pass_rate(&conn, "none").await.unwrap(), None);
    insert_skill_eval_run(
        &conn,
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 2,
            passed: 1,
            pass_rate: Some(0.5),
            without_pass_rate: None,
            skill_words: None,
            walk_secs: None,
            identity: None,
        },
    )
    .await
    .unwrap();
    insert_skill_eval_run(
        &conn,
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 2,
            passed: 2,
            pass_rate: Some(1.0),
            without_pass_rate: None,
            skill_words: None,
            walk_secs: None,
            identity: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(max_pass_rate(&conn, "harness").await.unwrap(), Some(1.0));
}

/// The SQL summary matches the per-run aggregation and honors `since`.
#[tokio::test(flavor = "current_thread")]
async fn skill_eval_summary_aggregates_history() {
    let dir = tempfile::tempdir().unwrap();
    let conn = crate::migrate::connect_and_migrate(dir.path())
        .await
        .unwrap();
    for rate in [0.5, 1.0, 0.75] {
        insert_skill_eval_run(
            &conn,
            &NewSkillEvalRun {
                skill_name: "harness",
                mode: EvalMode::Deterministic,
                graded: 4,
                passed: 3,
                pass_rate: Some(rate),
                without_pass_rate: None,
                skill_words: None,
                walk_secs: None,
                identity: None,
            },
        )
        .await
        .unwrap();
    }

    let summary = skill_eval_summary(&conn, None).await.unwrap();
    assert_eq!(summary.len(), 1);
    assert_eq!(summary[0].runs, 3);
    assert_eq!(summary[0].best_pass_rate, Some(1.0));
    assert_eq!(summary[0].latest_pass_rate, Some(0.75));

    // A future cutoff filters every run out.
    let empty = skill_eval_summary(&conn, Some(i64::MAX)).await.unwrap();
    assert_eq!(empty.len(), 0);
}

/// A failure midway through a direct `insert_dim_rates` call keeps no rows.
#[tokio::test(flavor = "current_thread")]
async fn insert_dim_rates_is_atomic_when_called_directly() {
    let dir = connect();
    let conn = open(&dir).await;
    let run_id = insert_skill_eval_run(
        &conn,
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 2,
            passed: 1,
            pass_rate: Some(0.5),
            without_pass_rate: None,
            skill_words: None,
            walk_secs: None,
            identity: None,
        },
    )
    .await
    .unwrap();
    let rate = |dim| NewSkillEvalDimRate {
        dim,
        graded: 1,
        passed: 1,
        without_passed: None,
    };
    // The repeated dimension violates the (run_id, dim) primary key on row two.
    let result = insert_dim_rates(&conn, run_id, &[rate("a"), rate("b"), rate("a")]).await;
    assert!(result.is_err());
    assert_eq!(dim_rates_for_run(&conn, run_id).await.unwrap().len(), 0);
}

/// Lift columns round-trip and dim breakdown rows attach to their run.
#[tokio::test(flavor = "current_thread")]
async fn lift_columns_and_dim_rates_roundtrip() {
    let dir = connect();
    let conn = open(&dir).await;
    let run_id = insert_skill_eval_run(
        &conn,
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 10,
            passed: 8,
            pass_rate: Some(0.8),
            without_pass_rate: Some(0.4),
            skill_words: Some(754),
            walk_secs: Some(12.5),
            identity: None,
        },
    )
    .await
    .unwrap();
    insert_dim_rates(
        &conn,
        run_id,
        &[
            NewSkillEvalDimRate {
                dim: "effectiveness",
                graded: 6,
                passed: 6,
                without_passed: Some(2),
            },
            NewSkillEvalDimRate {
                dim: "discoverability",
                graded: 4,
                passed: 2,
                without_passed: None,
            },
        ],
    )
    .await
    .unwrap();

    let latest = latest_eval_run(&conn, "harness").await.unwrap().unwrap();
    assert_eq!(latest.id, run_id);
    assert_eq!(latest.mode, EvalMode::Deterministic);
    assert_eq!(latest.without_pass_rate, Some(0.4));
    assert_eq!(latest.skill_words, Some(754));
    assert_eq!(latest.walk_secs, Some(12.5));
    assert!(latest_eval_run(&conn, "ghost").await.unwrap().is_none());

    let rates = dim_rates_for_run(&conn, run_id).await.unwrap();
    assert_eq!(rates.len(), 2);
    assert_eq!(rates[0].dim, "discoverability");
    assert_eq!(rates[0].without_passed, None);
    assert_eq!(rates[1].dim, "effectiveness");
    assert_eq!(rates[1].passed, 6);
    assert_eq!(rates[1].without_passed, Some(2));
    assert_eq!(
        dim_rates_for_run(&conn, run_id + 999).await.unwrap().len(),
        0
    );
}

/// The identity travels with the run it describes and reads back intact (#878).
#[tokio::test(flavor = "current_thread")]
async fn identity_round_trips_with_the_run() {
    let dir = connect();
    let conn = open(&dir).await;
    let json = r#"{"schema":1,"agent":{"model":"model-a"}}"#;
    let record = NewRunIdentity {
        version: 1,
        digest: "digest-a",
        json,
        subject_digest: "subject-a",
    };

    let run_id = record_eval_run(
        &conn,
        &crate::repo_skill_eval::NewSkillEval {
            skill_name: "harness",
            prompt: None,
            expected_outcome: None,
            pass_rate: Some(1.0),
        },
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 1,
            passed: 1,
            pass_rate: Some(1.0),
            without_pass_rate: None,
            skill_words: None,
            walk_secs: None,
            identity: Some(&record),
        },
        &[],
    )
    .await
    .unwrap();

    let runs = list_skill_eval_runs(&conn, "harness").await.unwrap();
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    assert_eq!(run.id, run_id);
    assert_eq!(run.identity_version, Some(1));
    assert_eq!(run.identity_digest.as_deref(), Some("digest-a"));
    assert_eq!(run.identity_json.as_deref(), Some(json));
    assert_eq!(run.subject_digest.as_deref(), Some("subject-a"));
    let latest = latest_eval_run(&conn, "harness").await.unwrap().unwrap();
    assert_eq!(latest.identity_digest.as_deref(), Some("digest-a"));
}

/// A row recorded before identities existed stays readable with a `None`
/// identity, which the comparison reports instead of treating as equal (#878).
#[tokio::test(flavor = "current_thread")]
async fn a_legacy_row_reads_back_without_an_identity() {
    let dir = connect();
    let conn = open(&dir).await;
    insert_skill_eval_run(
        &conn,
        &NewSkillEvalRun {
            skill_name: "harness",
            mode: EvalMode::Deterministic,
            graded: 2,
            passed: 1,
            pass_rate: Some(0.5),
            without_pass_rate: None,
            skill_words: None,
            walk_secs: None,
            identity: None,
        },
    )
    .await
    .unwrap();

    let runs = list_skill_eval_runs(&conn, "harness").await.unwrap();
    assert_eq!(runs[0].pass_rate, Some(0.5));
    assert_eq!(runs[0].identity_version, None);
    assert_eq!(runs[0].identity_digest, None);
    assert_eq!(runs[0].identity_json, None);
    assert_eq!(runs[0].subject_digest, None);
}
