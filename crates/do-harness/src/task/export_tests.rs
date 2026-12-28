#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;
use std::sync::Arc;

use tokio::sync::Barrier;

use super::*;

/// Writers publishing the same target at the same time.
const CONCURRENT_WRITERS: usize = 4;

/// Inserts one pending task and returns its id.
async fn seed_task(root: &Path, title: &str) -> i64 {
    let conn = do_harness_db::connect_and_migrate(root).await.unwrap();
    let (id, _) = do_harness_db::insert_task_with_event(
        &conn,
        &do_harness_db::NewTask {
            title,
            method: Some("vertical-event-slice"),
            subtask_index: 0,
            precondition: None,
            parent_id: None,
        },
    )
    .await
    .unwrap();
    id
}

/// Sorted names in `dir`, so a test can assert exactly what a publication left
/// behind — a completed publication leaves no temporary sibling.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The database rows as JSON, so a test can prove `import` wrote nothing.
async fn database_rows(root: &Path) -> serde_json::Value {
    let conn = do_harness_db::connect_and_migrate(root).await.unwrap();
    let tasks = do_harness_db::list_tasks(&conn).await.unwrap();
    serde_json::to_value(tasks).unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn export_writes_task_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let _ = do_harness_db::insert_task_with_event(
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

    let count = export_tasks(dir.path(), None, false, Format::Json)
        .await
        .unwrap();

    assert_eq!(count, 1);
    let text = fs::read_to_string(dir.path().join("plans/tasks.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["tasks"][0]["title"], "slice");
    assert_eq!(parsed["tasks"][0]["status"], "pending");
    assert_eq!(parsed["tasks"][0]["method"], "vertical-event-slice");
    assert_eq!(parsed["summary"]["pending"], 1);
    assert_eq!(parsed["summary"]["done"], 0);
}

/// `import --check` passes on a fresh export and fails after database drift.
#[tokio::test(flavor = "current_thread")]
async fn import_check_detects_snapshot_drift() {
    let dir = tempfile::tempdir().unwrap();
    let task_id = {
        let conn = do_harness_db::connect_and_migrate(dir.path())
            .await
            .unwrap();
        let (id, _) = do_harness_db::insert_task_with_event(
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
        id
    };
    export_tasks(dir.path(), None, false, Format::Json)
        .await
        .unwrap();

    import_tasks(dir.path(), None, true).await.unwrap();

    // Drift the database after exporting, then the check must fail.
    {
        let conn = do_harness_db::connect_and_migrate(dir.path())
            .await
            .unwrap();
        do_harness_db::advance_subtask_with_event(&conn, task_id, None)
            .await
            .unwrap();
    }
    let err = import_tasks(dir.path(), None, true).await.unwrap_err();
    assert!(err.to_string().contains("drift"), "{err}");
}

#[tokio::test(flavor = "current_thread")]
async fn export_writes_empty_snapshot_without_tasks() {
    let dir = tempfile::tempdir().unwrap();
    let count = export_tasks(dir.path(), None, false, Format::Json)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let text = fs::read_to_string(dir.path().join("plans/tasks.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["tasks"].as_array().unwrap().len(), 0);
}

/// Two outputs whose targets share a stem (`tasks.json` and `tasks.txt`) used
/// to share one `tasks.tmp` sibling, so one writer could publish its bytes
/// under the other's name or lose the source of its rename. Synchronized
/// writers must publish both payloads intact and leave no sibling behind.
#[tokio::test(flavor = "current_thread")]
async fn synchronized_same_stem_writers_publish_both_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let id = seed_task(root, "slice").await;
    let json_target = root.join("out").join("tasks.json");
    let text_target = root.join("out").join("tasks.txt");

    let barrier = Arc::new(Barrier::new(2));
    let json_barrier = barrier.clone();
    let text_barrier = barrier.clone();
    let json_out = json_target.clone();
    let text_out = text_target.clone();
    let (json, text) = tokio::join!(
        async move {
            json_barrier.wait().await;
            export_tasks(root, Some(&json_out), false, Format::Json).await
        },
        async move {
            text_barrier.wait().await;
            export_tasks(root, Some(&text_out), false, Format::Text).await
        }
    );
    assert_eq!(json.unwrap(), 1);
    assert_eq!(text.unwrap(), 1);

    let published: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&json_target).unwrap()).unwrap();
    assert_eq!(published["tasks"][0]["id"], id);
    assert_eq!(published["tasks"][0]["title"], "slice");
    assert_eq!(published["summary"]["pending"], 1);
    assert_eq!(
        fs::read_to_string(&text_target).unwrap(),
        format!("{id}: slice [pending]\n")
    );
    assert_eq!(
        names(&root.join("out")),
        vec!["tasks.json".to_owned(), "tasks.txt".to_owned()]
    );
}

/// Concurrent writers of one target each publish their own sibling, so the
/// surviving file is always one writer's complete snapshot.
#[tokio::test(flavor = "current_thread")]
async fn concurrent_same_target_writers_publish_one_complete_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let id = seed_task(&root, "slice").await;
    let target = root.join("out").join("tasks.json");

    let barrier = Arc::new(Barrier::new(CONCURRENT_WRITERS));
    let mut handles = Vec::new();
    for _ in 0..CONCURRENT_WRITERS {
        let barrier = barrier.clone();
        let root = root.clone();
        let target = target.clone();
        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            export_tasks(&root, Some(&target), false, Format::Json).await
        }));
    }
    for handle in handles {
        assert_eq!(handle.await.unwrap().unwrap(), 1);
    }

    let published: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(published["tasks"][0]["id"], id);
    assert_eq!(published["tasks"][0]["title"], "slice");
    assert_eq!(published["summary"]["pending"], 1);
    assert_eq!(names(&root.join("out")), vec!["tasks.json".to_owned()]);
}

/// An unrelated `tasks.tmp` in the destination directory belongs to nobody this
/// export may touch: the publication picks its own sibling instead.
#[tokio::test(flavor = "current_thread")]
async fn export_preserves_a_foreign_tmp_sibling() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    seed_task(root, "slice").await;
    let plans = root.join("plans");
    fs::create_dir_all(&plans).unwrap();
    let sentinel = plans.join("tasks.tmp");
    fs::write(&sentinel, "foreign\n").unwrap();

    export_tasks(root, None, false, Format::Json).await.unwrap();

    assert_eq!(fs::read_to_string(&sentinel).unwrap(), "foreign\n");
    let published: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(plans.join("tasks.json")).unwrap()).unwrap();
    assert_eq!(published["tasks"][0]["title"], "slice");
    assert_eq!(
        names(&plans),
        vec!["tasks.json".to_owned(), "tasks.tmp".to_owned()]
    );
}

/// A target that already ends in `.tmp` must not become its own sibling.
#[tokio::test(flavor = "current_thread")]
async fn export_replaces_a_target_whose_name_ends_in_tmp() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    seed_task(root, "slice").await;
    let target = root.join("out").join("tasks.tmp");

    export_tasks(root, Some(&target), false, Format::Json)
        .await
        .unwrap();

    let published: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(published["tasks"][0]["title"], "slice");
    assert_eq!(names(&root.join("out")), vec!["tasks.tmp".to_owned()]);
}

/// A failed replacement reports the target and removes only this invocation's
/// sibling, so no orphan file survives the failure.
#[tokio::test(flavor = "current_thread")]
async fn failed_publication_removes_its_own_sibling() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    seed_task(root, "slice").await;
    let target = root.join("out").join("tasks.json");
    // A directory cannot be replaced by a rename, which forces the failure.
    fs::create_dir_all(&target).unwrap();

    let error = export_tasks(root, Some(&target), false, Format::Json)
        .await
        .unwrap_err();

    assert!(error.to_string().contains("failed to replace"), "{error}");
    assert!(target.is_dir());
    assert_eq!(names(&root.join("out")), vec!["tasks.json".to_owned()]);
}

/// A verbatim copy of a real row matches the database, so the reverse
/// membership check alone would validate it. The repeated id must fail the
/// import instead, with or without `--check`, and change nothing.
#[tokio::test(flavor = "current_thread")]
async fn import_refuses_a_repeated_task_id_without_touching_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let id = seed_task(root, "slice").await;
    export_tasks(root, None, false, Format::Json).await.unwrap();
    let path = root.join("plans/tasks.json");
    let mut snapshot: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let tasks = snapshot["tasks"].as_array_mut().unwrap();
    let copy = tasks[0].clone();
    tasks.push(copy);
    let duplicated = serde_json::to_string_pretty(&snapshot).unwrap();
    fs::write(&path, &duplicated).unwrap();

    let before = database_rows(root).await;
    let error = import_tasks(root, None, true).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains(&format!("lists task {id} more than once")),
        "{error}"
    );
    assert!(import_tasks(root, None, false).await.is_err());
    assert_eq!(database_rows(root).await, before);
    assert_eq!(fs::read_to_string(&path).unwrap(), duplicated);
}

/// `TaskSnapshot` is a stability contract: it round-trips and rejects stale
/// payloads that carry unknown fields.
#[test]
fn task_snapshot_round_trips_and_rejects_unknown_fields() {
    let snapshot = TaskSnapshot {
        exported_at: 1_700_000_000,
        tasks: vec![],
        summary: TaskSummary {
            pending: 0,
            in_progress: 0,
            done: 0,
            failed: 0,
        },
    };
    let json = serde_json::to_string(&snapshot).unwrap();
    let parsed: TaskSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.exported_at, snapshot.exported_at);
    assert!(
        serde_json::from_str::<TaskSnapshot>(r#"{"exported_at":0,"tasks":[],"extra":1}"#).is_err()
    );
}
