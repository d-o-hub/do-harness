//! Acceptance fixtures for duplicate-cluster supersede closures (#726).
//!
//! Clustering used to treat "same changed paths and same base commit" as proof
//! that two pull requests made the same change, so two different edits to one
//! file superseded each other. These cases build *real* Git objects — branches
//! whose trees genuinely differ — and drive the real binary against the fake
//! `gh` transport, so every assertion is about the closure decision rather than
//! about a mocked tree string.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
use serde_json::{Value, json};

#[cfg(unix)]
mod support;
#[cfg(unix)]
use support::pr_sweep::{run_sweep, setup, write_pr_list, write_view};
#[cfg(unix)]
use support::{git, git_command};

#[cfg(unix)]
use std::path::Path;

/// A repository whose two branches edit one file differently.
#[cfg(unix)]
struct Divergent {
    /// Pinned base commit both branches start from.
    base: String,
    /// First branch head.
    one: String,
    /// Second branch head.
    two: String,
    /// Result tree of merging `one` onto `base`.
    one_tree: String,
    /// Result tree of merging `two` onto `base`.
    two_tree: String,
}

/// Runs `git <args>` and returns trimmed stdout.
#[cfg(unix)]
fn rev(root: &Path, args: &[&str]) -> String {
    let output = git_command(root).args(args).output().expect("spawn git");
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Writes `file`, commits it, and returns the new commit.
#[cfg(unix)]
fn commit(root: &Path, file: &str, body: &str, message: &str) -> String {
    std::fs::write(root.join(file), body).unwrap();
    git(root, &["add", file]);
    git(root, &["commit", "-q", "-m", message]);
    rev(root, &["rev-parse", "HEAD"])
}

/// Builds two branches that both touch `parser.txt` and produce different trees.
#[cfg(unix)]
fn divergent_repository(root: &Path) -> Divergent {
    let trunk = rev(root, &["symbolic-ref", "--short", "HEAD"]);
    let base = commit(root, "parser.txt", "line\n", "base");
    git(root, &["checkout", "-q", "-b", "topic-one"]);
    let one = commit(root, "parser.txt", "line\nempty\n", "one: skip empty lines");
    git(root, &["checkout", "-q", &trunk]);
    git(root, &["checkout", "-q", "-b", "topic-two"]);
    let two = commit(root, "parser.txt", "line\nüñî\n", "two: accept unicode");
    git(root, &["checkout", "-q", &trunk]);
    let one_tree = rev(root, &["rev-parse", &format!("{one}^{{tree}}")]);
    let two_tree = rev(root, &["rev-parse", &format!("{two}^{{tree}}")]);
    assert_ne!(
        one_tree, two_tree,
        "the fixture must produce different trees or it proves nothing"
    );
    Divergent {
        base,
        one,
        two,
        one_tree,
        two_tree,
    }
}

/// Two owned PRs sharing a base commit, a target branch and one changed file.
///
/// The loser (`10`) is older, so the keeper rules rank `11`; the worklist order
/// then processes `10` first, before anything can merge the keeper.
#[cfg(unix)]
fn write_cluster(root: &Path, base: &str, one: &str, two: &str) {
    write_pr_list(
        root,
        &json!([
            cluster_entry(10, base, "main", one, "2026-10-02T00:00:00Z"),
            cluster_entry(11, base, "main", two, "2026-10-03T00:00:00Z"),
        ]),
    );
    write_view(root, 10, &json!({ "baseRefOid": base, "headRefOid": one }));
    write_view(root, 11, &json!({ "baseRefOid": base, "headRefOid": two }));
    for pr in [10, 11] {
        std::fs::write(
            root.join(format!("files_{pr}.json")),
            json!([{ "filename": "parser.txt" }]).to_string(),
        )
        .unwrap();
    }
}

/// One inventory entry.
#[cfg(unix)]
fn cluster_entry(pr: u64, base: &str, base_name: &str, head: &str, updated: &str) -> Value {
    json!({
        "number": pr,
        "title": format!("pr {pr}"),
        "url": format!("https://github.com/acme/widget/pull/{pr}"),
        "author": { "login": "d-o-hub" },
        "createdAt": "2026-10-01T00:00:00Z",
        "updatedAt": updated,
        "state": "OPEN",
        "isDraft": false,
        "baseRefName": base_name,
        "baseRefOid": base,
        "headRefName": format!("topic-{pr}"),
        "headRefOid": head,
        "mergeStateStatus": "CLEAN",
        "labels": [],
        "headRepository": { "nameWithOwner": "acme/widget" }
    })
}

/// Every `gh pr close` invocation the sweep made, in order.
#[cfg(unix)]
fn close_calls(root: &Path) -> Vec<String> {
    support::pr_sweep::mutations(root)
        .into_iter()
        .filter(|call| call.starts_with("pr close"))
        .collect()
}

/// The sweep report row for one PR.
#[cfg(unix)]
fn row(report: &Value, pr: u64) -> Value {
    report["prs"]
        .as_array()
        .expect("prs array")
        .iter()
        .find(|row| row["number"] == json!(pr))
        .cloned()
        .unwrap_or_else(|| panic!("no report row for #{pr}: {report}"))
}

#[cfg(unix)]
const MERGE_ARGS: [&str; 7] = [
    "pr",
    "sweep",
    "--all",
    "--execute",
    "--merge",
    "--format",
    "json",
];

#[cfg(unix)]
#[test]
fn different_trees_on_one_path_close_nothing() {
    let (dir, bin) = setup();
    let root = dir.path();
    let fixture = divergent_repository(root);
    write_cluster(root, &fixture.base, &fixture.one, &fixture.two);

    let (code, stdout, stderr) = run_sweep(root, &bin, &MERGE_ARGS);
    assert_eq!(code, Some(0), "sweep failed: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");

    assert_eq!(
        close_calls(root),
        [] as [String; 0],
        "a path-and-base match is not proof of a duplicate"
    );
    let loser = row(&report, 10);
    assert_eq!(loser["outcome"], "blocked", "report={report}");
    assert_eq!(loser["reasons"][0]["code"], "supersede_tree_unproven");
    assert_eq!(loser["cluster"]["role"], "loser");
    assert_eq!(loser["cluster"]["base_ref_oid"], fixture.base.as_str());
    assert_eq!(loser["cluster"]["keeper_head"], fixture.two.as_str());
    let held = loser["cluster"]["held"].as_str().unwrap();
    assert!(
        held.contains(&fixture.one_tree),
        "the hold must name the tree that disagreed: {loser}"
    );
    assert!(
        held.contains(&fixture.two_tree),
        "the hold must name both trees so a reader can see the disagreement: {loser}"
    );
    assert!(loser["cluster"]["result_tree"].is_null());
}

#[cfg(unix)]
#[test]
fn equal_result_trees_still_supersede() {
    let (dir, bin) = setup();
    let root = dir.path();
    let trunk = rev(root, &["symbolic-ref", "--short", "HEAD"]);
    let base = commit(root, "parser.txt", "line\n", "base");
    git(root, &["checkout", "-q", "-b", "topic-one"]);
    let one = commit(root, "parser.txt", "line\nplus\n", "one");
    git(root, &["checkout", "-q", &trunk]);
    git(root, &["checkout", "-q", "-b", "topic-two"]);
    let two = commit(root, "parser.txt", "line\nplus\n", "two");
    git(root, &["checkout", "-q", &trunk]);
    let shared_tree = rev(root, &["rev-parse", &format!("{one}^{{tree}}")]);
    assert_eq!(
        shared_tree,
        rev(root, &["rev-parse", &format!("{two}^{{tree}}")])
    );
    assert_ne!(one, two, "distinct commits are what the keeper rule ranks");

    write_cluster(root, &base, &one, &two);
    let (code, stdout, stderr) = run_sweep(root, &bin, &MERGE_ARGS);
    assert_eq!(code, Some(0), "sweep failed: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");

    let loser = row(&report, 10);
    assert_eq!(loser["outcome"], "closed_superseded", "report={report}");
    assert_eq!(loser["cluster"]["result_tree"], shared_tree.as_str());
    assert!(loser["cluster"]["held"].is_null());
    let closes = close_calls(root);
    assert_eq!(closes.len(), 1, "exactly one supersede closure: {closes:?}");
    assert!(closes[0].starts_with("pr close 10"));
}

#[cfg(unix)]
#[test]
fn equal_base_oid_on_another_target_branch_is_not_a_cluster() {
    let (dir, bin) = setup();
    let root = dir.path();
    let fixture = divergent_repository(root);
    write_pr_list(
        root,
        &json!([
            cluster_entry(
                10,
                &fixture.base,
                "main",
                &fixture.one,
                "2026-10-02T00:00:00Z"
            ),
            cluster_entry(
                11,
                &fixture.base,
                "release",
                &fixture.two,
                "2026-10-03T00:00:00Z"
            ),
        ]),
    );
    write_view(
        root,
        10,
        &json!({ "baseRefOid": &fixture.base, "headRefOid": &fixture.one }),
    );
    write_view(
        root,
        11,
        &json!({ "baseRefName": "release", "baseRefOid": &fixture.base, "headRefOid": &fixture.two }),
    );
    for pr in [10, 11] {
        std::fs::write(
            root.join(format!("files_{pr}.json")),
            json!([{ "filename": "parser.txt" }]).to_string(),
        )
        .unwrap();
    }

    let (code, stdout, stderr) = run_sweep(root, &bin, &MERGE_ARGS);
    assert_eq!(code, Some(0), "sweep failed: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(close_calls(root), [] as [String; 0]);
    for pr in [10, 11] {
        assert!(
            row(&report, pr)["cluster"].is_null(),
            "a different target branch is not a duplicate: {}",
            row(&report, pr)
        );
    }
}

#[cfg(unix)]
#[test]
fn a_moved_head_refuses_the_closure() {
    let (dir, bin) = setup();
    let root = dir.path();
    let trunk = rev(root, &["symbolic-ref", "--short", "HEAD"]);
    let base = commit(root, "parser.txt", "line\n", "base");
    git(root, &["checkout", "-q", "-b", "topic-one"]);
    let one = commit(root, "parser.txt", "line\nplus\n", "one");
    git(root, &["checkout", "-q", &trunk]);
    git(root, &["checkout", "-q", "-b", "topic-two"]);
    let two = commit(root, "parser.txt", "line\nplus\n", "two");
    git(root, &["checkout", "-q", &trunk]);
    write_cluster(root, &base, &one, &two);
    // The inventory still advertises `one`, but the PR has since been pushed to.
    write_view(
        root,
        10,
        &json!({ "baseRefOid": &base, "headRefOid": &two }),
    );

    let (code, stdout, stderr) = run_sweep(root, &bin, &MERGE_ARGS);
    assert_eq!(code, Some(0), "sweep failed: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(
        close_calls(root),
        [] as [String; 0],
        "a moved head invalidates the planned proof"
    );
    let loser = row(&report, 10);
    assert_eq!(loser["outcome"], "blocked", "report={report}");
    assert_eq!(loser["reasons"][0]["code"], "snapshot_moved");
    assert!(
        loser["reasons"][0]["message"]
            .as_str()
            .unwrap()
            .contains("head moved"),
        "the reason must name the movement: {loser}"
    );
}

#[cfg(unix)]
#[test]
fn an_unprovable_tree_holds_the_cluster() {
    let (dir, bin) = setup();
    let root = dir.path();
    let fixture = divergent_repository(root);
    let missing = "9999999999999999999999999999999999999999";
    write_cluster(root, &fixture.base, &fixture.one, missing);

    let (code, stdout, stderr) = run_sweep(root, &bin, &MERGE_ARGS);
    assert_eq!(code, Some(0), "sweep failed: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(close_calls(root), [] as [String; 0]);
    let loser = row(&report, 10);
    assert_eq!(loser["outcome"], "blocked", "report={report}");
    assert_eq!(loser["reasons"][0]["code"], "supersede_tree_unproven");
    assert!(
        loser["cluster"]["held"].as_str().unwrap().contains(missing),
        "the hold must name the commit it could not model: {loser}"
    );
}

#[cfg(unix)]
#[test]
fn dry_run_reports_the_held_proof() {
    let (dir, bin) = setup();
    let root = dir.path();
    let fixture = divergent_repository(root);
    write_cluster(root, &fixture.base, &fixture.one, &fixture.two);

    let (code, stdout, stderr) =
        run_sweep(root, &bin, &["pr", "sweep", "--all", "--format", "json"]);
    assert_eq!(code, Some(0), "dry run failed: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    let loser = row(&report, 10);
    assert_eq!(loser["outcome"], "blocked", "report={report}");
    assert!(
        loser["cluster"]["held"].is_string(),
        "a dry run must show why the cluster was held: {loser}"
    );
    assert!(loser["cluster"]["result_tree"].is_null());
    assert_eq!(support::pr_sweep::mutations(root), [] as [String; 0]);
}
