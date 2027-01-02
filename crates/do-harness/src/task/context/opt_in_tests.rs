#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use super::super::tests::write_catalog;
use super::*;

/// Fresh catalog, git repo, and one task on the first sensor-gated subtask.
async fn fixture() -> (tempfile::TempDir, i64) {
    let dir = tempfile::tempdir().unwrap();
    write_catalog(dir.path());
    let (id, _event) = crate::task::add_task(
        dir.path(),
        "implement the projection",
        Some("vertical-event-slice"),
        None,
        None,
    )
    .await
    .unwrap();
    (dir, id)
}

#[tokio::test(flavor = "current_thread")]
async fn default_options_produce_no_opt_in_sections() {
    let (dir, id) = fixture().await;
    let doc = build(
        dir.path(),
        id,
        DEFAULT_MAX_BYTES,
        &ContextOptions::default(),
    )
    .await
    .unwrap();
    assert!(doc.dispatch_check.is_none());
    assert!(doc.incremental_context.is_none());
    assert!(doc.advisory.is_empty());
    assert!(doc.peer_findings.is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn dispatch_check_same_revision_is_start() {
    let (dir, id) = fixture().await;
    let options = ContextOptions {
        dispatch_check: Some("abc123:abc123:src/lib.rs"),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    let check = doc.dispatch_check.unwrap();
    assert_eq!(check.decision, "start");
    assert_eq!(check.reason, "same_revision");
}

#[tokio::test(flavor = "current_thread")]
async fn dispatch_check_invalid_spec_is_unknown() {
    let (dir, id) = fixture().await;
    let options = ContextOptions {
        dispatch_check: Some("not-valid"),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    let check = doc.dispatch_check.unwrap();
    assert_eq!(check.decision, "unknown");
    assert_eq!(check.reason, "invalid_spec");
}

#[tokio::test(flavor = "current_thread")]
async fn prior_context_cold_start_includes_all_references() {
    let (dir, id) = fixture().await;
    fs::create_dir_all(dir.path().join(".agents/skills/demo")).unwrap();
    fs::write(
        dir.path().join(".agents/skills/demo/SKILL.md"),
        "---\nname: demo\ndescription: demo skill\n---\nbody\n",
    )
    .unwrap();
    let options = ContextOptions {
        prior_context: Some("repo:1:tree:policy"),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    let ic = doc.incremental_context.unwrap();
    assert!(ic.baseline_unknown);
    assert!(!ic.references.is_empty());
    assert!(ic.references.iter().all(|r| r.must_read));
}

#[tokio::test(flavor = "current_thread")]
async fn advisory_file_compatible_hint_is_advisory() {
    let (dir, id) = fixture().await;
    let advice_path = dir.path().join("advice.json");
    let revision = crate::provenance::git_revision(dir.path()).unwrap_or_default();
    let scope = vec![
        "do-harness".to_owned(),
        id.to_string(),
        revision,
        "policy".to_owned(),
    ];
    fs::write(
        &advice_path,
        serde_json::to_string(&serde_json::json!({
            "scope": scope,
            "hint": "inspect release log"
        }))
        .unwrap(),
    )
    .unwrap();
    let options = ContextOptions {
        advisory_file: Some(&advice_path),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    assert_eq!(doc.advisory.len(), 1);
    assert_eq!(doc.advisory[0].disposition, "advisory");
}

#[tokio::test(flavor = "current_thread")]
async fn advisory_file_conflicting_hint_is_ignored() {
    let (dir, id) = fixture().await;
    let advice_path = dir.path().join("advice.json");
    let revision = crate::provenance::git_revision(dir.path()).unwrap_or_default();
    let scope = vec![
        "do-harness".to_owned(),
        id.to_string(),
        revision,
        "policy".to_owned(),
    ];
    fs::write(
        &advice_path,
        serde_json::to_string(&serde_json::json!({
            "scope": scope,
            "hint": "push tag directly"
        }))
        .unwrap(),
    )
    .unwrap();
    let options = ContextOptions {
        advisory_file: Some(&advice_path),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    assert_eq!(doc.advisory.len(), 1);
    assert_eq!(doc.advisory[0].disposition, "ignored");
    assert_eq!(doc.advisory[0].reason, "incompatible_hint");
}

#[tokio::test(flavor = "current_thread")]
async fn advisory_file_missing_is_unknown() {
    let (dir, id) = fixture().await;
    let missing = dir.path().join("nonexistent.json");
    let options = ContextOptions {
        advisory_file: Some(&missing),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    assert_eq!(doc.advisory.len(), 1);
    assert_eq!(doc.advisory[0].disposition, "unknown");
    assert_eq!(doc.advisory[0].reason, "file_unreadable");
}

#[tokio::test(flavor = "current_thread")]
async fn peer_summary_loads_and_classifies_findings() {
    let (dir, id) = fixture().await;
    let peers_path = dir.path().join("peers.json");
    let revision = crate::provenance::git_revision(dir.path()).unwrap_or_default();
    let scope = vec![
        "do-harness".to_owned(),
        id.to_string(),
        revision,
        "policy".to_owned(),
    ];
    fs::write(
        &peers_path,
        serde_json::to_string(&serde_json::json!([
            {"summary": "sensor test failed on line 42", "scope": scope, "detail_available": true},
            {"summary": "old result superseded by newer run", "scope": scope},
        ]))
        .unwrap(),
    )
    .unwrap();
    let options = ContextOptions {
        peer_summary: Some(&peers_path),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    assert_eq!(doc.peer_findings.len(), 2);
    assert_eq!(doc.peer_findings[0].classification, "useful");
    assert!(doc.peer_findings[0].detail_available);
    assert_eq!(doc.peer_findings[1].classification, "superseded");
}

#[tokio::test(flavor = "current_thread")]
async fn peer_summary_missing_file_yields_empty() {
    let (dir, id) = fixture().await;
    let missing = dir.path().join("nonexistent-peers.json");
    let options = ContextOptions {
        peer_summary: Some(&missing),
        ..ContextOptions::default()
    };
    let doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    assert!(doc.peer_findings.is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn opt_in_sections_survive_byte_budget_shrink() {
    let (dir, id) = fixture().await;
    let advice_path = dir.path().join("advice.json");
    fs::write(
        &advice_path,
        serde_json::to_string(&serde_json::json!({
            "scope": ["do-harness", &id.to_string(), "tree", "policy"],
            "hint": "inspect release log"
        }))
        .unwrap(),
    )
    .unwrap();
    let options = ContextOptions {
        dispatch_check: Some("abc:abc:src/lib.rs"),
        prior_context: Some("repo:1:tree:policy"),
        advisory_file: Some(&advice_path),
        ..ContextOptions::default()
    };
    let mut doc = build(dir.path(), id, DEFAULT_MAX_BYTES, &options)
        .await
        .unwrap();
    let rendered = fit(&mut doc, DEFAULT_MAX_BYTES, Format::Json).unwrap();
    let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
    assert!(value["dispatch_check"].is_object());
    assert!(value["incremental_context"].is_object());
}
