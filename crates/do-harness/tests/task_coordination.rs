//! Real-CLI acceptance fixtures for the local coordination protocol (#753):
//! readiness, fenced claims, dependency edges, and integration barriers.
//!
//! Each case drives the built binary over a disposable git workspace and its
//! state database, proving the documented contract: exactly one claim winner
//! per task, typed refusals for the loser, stale tokens rejected after
//! recovery, and a dependent task blocked until combined predecessor work is
//! verified fresh.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

mod support;

use support::{git, harness, run};

/// A committed generic-language workspace with a passing `test` sensor.
fn repo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    fs::create_dir_all(root.join("plans")).unwrap();
    fs::write(
        root.join("do-harness.toml"),
        "[[sensors]]\nname = \"test\"\nargv = [\"true\"]\n",
    )
    .unwrap();
    fs::write(root.join(".gitignore"), ".do-harness/\n").unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "init"]);
    (dir, root)
}

fn task_cmd(root: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let mut cmd = harness(root);
    cmd.args(["task"]).args(args);
    run(&mut cmd)
}

fn must_task(root: &Path, args: &[&str]) -> Value {
    let (code, stdout, stderr) = task_cmd(root, args);
    assert_eq!(code, Some(0), "stderr: {stderr}; args: {args:?}");
    serde_json::from_str(&stdout).unwrap_or(Value::Null)
}

fn add_task(root: &Path, title: &str) -> i64 {
    must_task(root, &["add", title]);
    let value = must_task(root, &["list", "--format", "json"]);
    value["tasks"]
        .as_array()
        .and_then(|tasks| {
            tasks
                .iter()
                .find(|task| task["title"] == Value::String(title.to_owned()))
        })
        .and_then(|task| task["id"].as_i64())
        .unwrap()
}

fn head(root: &Path) -> String {
    let output = harness(root);
    let _ = output;
    let mut git_cmd = Command::new("git");
    git_cmd.args(["rev-parse", "HEAD"]).current_dir(root);
    let out = git_cmd.output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn commit(root: &Path, message: &str) {
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", message]);
}

/// Two concurrent CLI processes claiming the same task yield exactly one
/// winner; the loser receives a typed reason and no coordination state is
/// duplicated.
#[test]
fn two_claim_processes_yield_exactly_one_winner() {
    let (_dir, root) = repo();
    let id = add_task(&root, "contended");

    let claim = |owner: &str| {
        let mut cmd = harness(&root);
        cmd.args(["task", "claim", &id.to_string(), "--owner", owner]);
        run(&mut cmd)
    };
    let (a, b) = std::thread::scope(|scope| {
        let first = scope.spawn(|| claim("worker-a"));
        let second = scope.spawn(|| claim("worker-b"));
        (first.join().unwrap(), second.join().unwrap())
    });

    let winners = [&a, &b]
        .iter()
        .filter(|(code, _, _)| *code == Some(0))
        .count();
    assert_eq!(winners, 1, "a: {a:?}\nb: {b:?}");
    let (_, _, loser_stderr) = [&a, &b]
        .iter()
        .find(|(code, _, _)| *code != Some(0))
        .unwrap();
    assert!(
        loser_stderr.contains("claim refused"),
        "the loser must receive a typed refusal, got: {loser_stderr}"
    );

    let claims = must_task(&root, &["claims", "--format", "json"]);
    let active: Vec<&Value> = claims
        .as_array()
        .unwrap()
        .iter()
        .filter(|claim| claim["released_at"].is_null())
        .collect();
    assert_eq!(active.len(), 1, "exactly one active claim row: {claims}");
}

/// The full dependency + claim + barrier lifecycle, driven through the CLI.
#[test]
#[allow(clippy::too_many_lines)]
fn dependent_task_stays_blocked_until_combined_evidence_is_fresh() {
    let (_dir, root) = repo();
    let predecessor = add_task(&root, "predecessor");
    let dependent = add_task(&root, "dependent");

    // Invalid graphs are refused: self edges, missing tasks, cycles.
    let (code, _, err) = task_cmd(
        &root,
        &[
            "dep",
            "add",
            &dependent.to_string(),
            "--on",
            &dependent.to_string(),
        ],
    );
    assert_ne!(code, Some(0), "self edge refused: {err}");
    let (code, _, err) = task_cmd(
        &root,
        &["dep", "add", &dependent.to_string(), "--on", "999"],
    );
    assert_ne!(code, Some(0), "missing task refused: {err}");

    must_task(
        &root,
        &[
            "dep",
            "add",
            &dependent.to_string(),
            "--on",
            &predecessor.to_string(),
            "--barrier",
        ],
    );
    let (code, _, err) = task_cmd(
        &root,
        &[
            "dep",
            "add",
            &predecessor.to_string(),
            "--on",
            &dependent.to_string(),
        ],
    );
    assert_ne!(code, Some(0), "cycle refused: {err}");

    // Readiness reports the open dependency, deterministically.
    let report = must_task(
        &root,
        &["ready", &dependent.to_string(), "--format", "json"],
    );
    assert_eq!(report["ready"], false);
    assert_eq!(report["blockers"][0]["code"], "dependency_open");

    // The dependent cannot be claimed while blocked.
    let (code, _, err) = task_cmd(&root, &["claim", &dependent.to_string(), "--owner", "w"]);
    assert_ne!(code, Some(0), "blocked claim refused: {err}");

    // Complete the predecessor, then combine and verify in the integration
    // checkout (this fixture's HEAD).
    must_task(&root, &["done", &predecessor.to_string()]);
    let report = must_task(
        &root,
        &["ready", &dependent.to_string(), "--format", "json"],
    );
    assert_eq!(report["ready"], false, "still blocked: {report}");
    assert_eq!(report["blockers"][0]["code"], "barrier_missing");

    // Individually green predecessors are not enough: a receipt for the wrong
    // predecessor set is refused.
    let (code, _, err) = task_cmd(
        &root,
        &[
            "barrier",
            &dependent.to_string(),
            "--revision",
            "deadbeef",
            "--predecessor",
            &format!("{dependent}=rev"),
        ],
    );
    assert_ne!(code, Some(0), "wrong-scope receipt refused: {err}");

    // Record the receipt bound to the exact integrated revision.
    let revision = head(&root);
    must_task(
        &root,
        &[
            "barrier",
            &dependent.to_string(),
            "--revision",
            &revision,
            "--predecessor",
            &format!("{predecessor}={revision}"),
        ],
    );
    let report = must_task(
        &root,
        &["ready", &dependent.to_string(), "--format", "json"],
    );
    assert_eq!(report["ready"], true, "ready after fresh receipt: {report}");

    // Advance the integration base: the receipt is stale, readiness flips.
    fs::write(root.join("notes.txt"), "combined change\n").unwrap();
    commit(&root, "integration base advanced");
    let report = must_task(
        &root,
        &["ready", &dependent.to_string(), "--format", "json"],
    );
    assert_eq!(
        report["ready"], false,
        "stale after base advanced: {report}"
    );
    assert_eq!(report["blockers"][0]["code"], "barrier_stale");

    // Re-verify and record against the new base, then claim and complete.
    let revision = head(&root);
    must_task(
        &root,
        &[
            "barrier",
            &dependent.to_string(),
            "--revision",
            &revision,
            "--predecessor",
            &format!("{predecessor}={revision}"),
        ],
    );
    let claim = must_task(
        &root,
        &[
            "claim",
            &dependent.to_string(),
            "--owner",
            "worker-1",
            "--scope",
            "src/**",
        ],
    );
    let token = claim["claim_token"].as_str().unwrap().to_owned();

    // A completion without the claim token is refused; with it, it succeeds.
    let (code, _, err) = task_cmd(&root, &["done", &dependent.to_string()]);
    assert_ne!(code, Some(0), "claimed completion needs a token: {err}");
    let (code, _, err) = task_cmd(&root, &["done", &dependent.to_string(), "--claim", &token]);
    assert_eq!(code, Some(0), "completion with token: {err}");

    // The completion released the claim in the same transaction.
    let claims = must_task(&root, &["claims", "--format", "json"]);
    assert!(
        claims
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["task_id"] == dependent && !c["released_at"].is_null())
    );
}

/// Explicit recovery invalidates the abandoned worker's token; a stale release
/// or completion is rejected with zero state or audit change.
#[test]
fn recovery_rejects_stale_writes_after_reclaim() {
    let (_dir, root) = repo();
    let id = add_task(&root, "orphaned");

    let claim = must_task(&root, &["claim", &id.to_string(), "--owner", "worker-1"]);
    let stale_token = claim["claim_token"].as_str().unwrap().to_owned();

    // Recovery is explicit: an unclaimed task has nothing to recover.
    must_task(&root, &["recover", &id.to_string()]);
    let (code, _, err) = task_cmd(&root, &["recover", &id.to_string()]);
    assert_ne!(code, Some(0), "double recovery refused: {err}");

    let reclaimed = must_task(&root, &["claim", &id.to_string(), "--owner", "worker-2"]);
    assert_eq!(reclaimed["fence"], 2, "the fencing generation increased");

    // The abandoned worker's token is stale forever.
    let (code, _, err) = task_cmd(
        &root,
        &["release", &id.to_string(), "--claim", &stale_token],
    );
    assert_ne!(code, Some(0), "stale release refused: {err}");
    let (code, _, err) = task_cmd(&root, &["done", &id.to_string(), "--claim", &stale_token]);
    assert_ne!(code, Some(0), "stale completion refused: {err}");
    let list = must_task(&root, &["list", "--format", "json"]);
    let status = list["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|task| task["id"] == id)
        .unwrap()["status"]
        .clone();
    assert_eq!(status, "pending", "no implicit task completion");

    // The current owner completes; the completion releases the claim in the
    // same transaction.
    let token = reclaimed["claim_token"].as_str().unwrap().to_owned();
    must_task(&root, &["done", &id.to_string(), "--claim", &token]);
    let claims = must_task(&root, &["claims", "--format", "json"]);
    assert!(
        claims
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["task_id"] == id && !c["released_at"].is_null())
    );
}

/// `task context` exposes bounded coordination facts without changing the
/// legacy document for uncoordinated tasks.
#[test]
fn context_exposes_coordination_and_legacy_tasks_stay_unchanged() {
    let (_dir, root) = repo();
    let plain = add_task(&root, "plain");
    let gated = add_task(&root, "gated");
    let predecessor = add_task(&root, "predecessor");
    must_task(
        &root,
        &[
            "dep",
            "add",
            &gated.to_string(),
            "--on",
            &predecessor.to_string(),
        ],
    );

    let plain_doc = must_task(&root, &["context", &plain.to_string(), "--format", "json"]);
    assert!(
        plain_doc.get("coordination").is_none(),
        "uncoordinated tasks keep the legacy context document"
    );

    let gated_doc = must_task(&root, &["context", &gated.to_string(), "--format", "json"]);
    let coordination = &gated_doc["coordination"];
    assert_eq!(coordination["ready"], false);
    assert_eq!(coordination["blockers"][0]["code"], "dependency_open");
    assert_eq!(coordination["depends_on"][0], predecessor);
}

/// Write scopes are conservative: overlapping or undeclared scopes are
/// refused while another claim is active.
#[test]
fn overlapping_write_scopes_are_refused() {
    let (_dir, root) = repo();
    let a = add_task(&root, "a");
    let b = add_task(&root, "b");
    let c = add_task(&root, "c");

    must_task(
        &root,
        &[
            "claim",
            &a.to_string(),
            "--owner",
            "w1",
            "--scope",
            "src/a/**",
        ],
    );
    let (code, _, err) = task_cmd(
        &root,
        &[
            "claim",
            &b.to_string(),
            "--owner",
            "w2",
            "--scope",
            "src/a/mod.rs",
        ],
    );
    assert_ne!(code, Some(0), "overlap refused: {err}");
    let (code, _, err) = task_cmd(&root, &["claim", &b.to_string(), "--owner", "w2"]);
    assert_ne!(code, Some(0), "undeclared scope refused: {err}");
    must_task(
        &root,
        &[
            "claim",
            &c.to_string(),
            "--owner",
            "w3",
            "--scope",
            "docs/**",
        ],
    );
}
