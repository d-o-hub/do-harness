//! Revision-bound evidence: a green decision cannot outlive what it judged
//! (#880, #891).
//!
//! Each case issues a real receipt from `pr ready --format json`, mutates one
//! authoritative input, and revalidates against the unchanged receipt. The
//! cases are the acceptance list from the issue: a moved head, a moved relevant
//! base, a changed required policy at a fixed head, an advisory edit that must
//! *not* invalidate anything, and a lookup that fails. Every refusal is proved
//! to carry the validation that resolves it, and no case is allowed to write.
//!
//! The provider precondition itself is exercised elsewhere, by the pinned
//! `--match-head-commit` merge and the `expected_head_sha` update-branch call:
//! these fixtures prove the local preflight, which stops before those commands
//! are ever reached.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
use serde_json::{Value, json};
#[cfg(unix)]
use std::path::Path;

#[cfg(unix)]
mod support;
#[cfg(unix)]
use support::pr_readiness::{fake_gh_router, run_pr};
#[cfg(unix)]
use support::pr_readiness_fixtures::{HEAD, green_checks, reason_codes, write_view};
#[cfg(unix)]
use support::pr_sweep::mutations;

/// Issues a receipt and returns the full report document.
#[cfg(unix)]
fn issue_receipt(root: &Path, bin: &Path, pr: u64) -> String {
    let (code, stdout, stderr) = run_pr(
        root,
        bin,
        &["pr", "ready", &pr.to_string(), "--format", "json"],
    );
    assert_eq!(code, Some(0), "a clean PR must authorize: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(report["ready"], true, "{stdout}");
    stdout
}

/// Writes the stored report and revalidates against it.
#[cfg(unix)]
fn revalidate(root: &Path, bin: &Path, pr: u64, document: &str) -> (Option<i32>, String, String) {
    let path = root.join("receipt.json");
    std::fs::write(&path, document).unwrap();
    run_pr(
        root,
        bin,
        &[
            "pr",
            "ready",
            &pr.to_string(),
            "--expected-receipt",
            path.to_str().unwrap(),
            "--format",
            "json",
        ],
    )
}

/// The stored report's first refusal reason.
#[cfg(unix)]
fn first_reason(stdout: &str) -> Value {
    let report: Value = serde_json::from_str(stdout).unwrap_or(Value::Null);
    report["authorization"]["reasons"][0].clone()
}

/// A ready PR whose fixtures the caller may then change.
#[cfg(unix)]
fn ready_pr(root: &Path, pr: u64) -> std::path::PathBuf {
    let bin = fake_gh_router(root);
    write_view(root, pr, &json!({}));
    green_checks(root);
    bin
}

#[cfg(unix)]
#[test]
fn a_changed_head_under_a_fixed_policy_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5001);
    let document = issue_receipt(root, &bin, 5001);

    write_view(root, 5001, &json!({ "headRefOid": "9".repeat(40) }));

    let (code, stdout, stderr) = revalidate(root, &bin, 5001, &document);
    assert_ne!(
        code,
        Some(0),
        "a moved head must not reuse evidence: {stderr}"
    );
    assert!(
        reason_codes(&stdout).iter().any(|c| c == "receipt_changed"),
        "{stdout}"
    );
    let reason = first_reason(&stdout);
    assert!(
        reason["next_step"]
            .as_str()
            .is_some_and(|step| step.contains("pr ready")),
        "a refusal must name the validation that resolves it: {stdout}"
    );
    assert_eq!(mutations(root), [] as [String; 0], "{stdout}");
}

#[cfg(unix)]
#[test]
fn a_changed_relevant_base_under_a_fixed_policy_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5002);
    let document = issue_receipt(root, &bin, 5002);

    write_view(root, 5002, &json!({ "baseRefOid": "8".repeat(40) }));

    let (code, stdout, stderr) = revalidate(root, &bin, 5002, &document);
    assert_ne!(
        code,
        Some(0),
        "a moved base must not reuse evidence: {stderr}"
    );
    assert!(
        reason_codes(&stdout).iter().any(|c| c == "receipt_changed"),
        "{stdout}"
    );
    assert_eq!(mutations(root), [] as [String; 0], "{stdout}");
}

#[cfg(unix)]
#[test]
fn a_changed_required_policy_at_a_fixed_head_requires_a_fresh_approval() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5003);
    let document = issue_receipt(root, &bin, 5003);
    let issued_policy = receipt_field(&document, "policy_identity");

    // One more required context, declared in the overlay *and* in the server
    // rules, and satisfied by a green run: the pull request is still green at
    // the same head, and the policy that decided is a different policy.
    require_audit(root);

    // The decision itself is still green, at the same head, under the new
    // policy — so the refusal below is about the evidence, not the PR.
    let refreshed_document = issue_receipt(root, &bin, 5003);
    assert_ne!(
        receipt_field(&refreshed_document, "policy_identity"),
        issued_policy,
        "a new required context must produce a new policy identity"
    );
    assert_eq!(
        receipt_field(&refreshed_document, "head_ref_oid"),
        receipt_field(&document, "head_ref_oid"),
        "the candidate revision is fixed, only the policy moved"
    );

    let (code, stdout, stderr) = revalidate(root, &bin, 5003, &document);
    assert_ne!(
        code,
        Some(0),
        "a changed policy must not reuse evidence: {stderr}"
    );
    assert!(
        reason_codes(&stdout)
            .iter()
            .any(|c| c == "receipt_policy_changed"),
        "the refusal names the policy, not a generic staleness: {stdout}"
    );
    let reason = first_reason(&stdout);
    assert!(
        reason["message"]
            .as_str()
            .is_some_and(|message| message.contains("required policy")),
        "{stdout}"
    );
    assert_eq!(mutations(root), [] as [String; 0], "{stdout}");
}

#[cfg(unix)]
#[test]
fn a_receipt_from_another_repository_is_refused_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5007);
    let document = issue_receipt(root, &bin, 5007);
    assert_eq!(
        receipt_field(&document, "repository"),
        json!("acme/widget"),
        "the receipt names the repository it authorizes"
    );

    // The same PR number and the same commit SHAs, in another repository: a
    // different decision, and not one this evidence may authorize.
    std::fs::write(
        root.join("view.json"),
        json!({
            "number": 5007,
            "url": "https://github.com/other/place/pull/5007",
            "baseRefName": "main",
            "baseRefOid": "1".repeat(40),
            "headRefName": "topic",
            "headRefOid": HEAD,
            "mergeStateStatus": "CLEAN",
            "mergeable": "MERGEABLE",
            "autoMergeRequest": null,
            "reviewDecision": "",
            "state": "OPEN",
            "isDraft": false,
            "labels": [],
            "headRepository": { "nameWithOwner": "acme/widget" }
        })
        .to_string(),
    )
    .unwrap();

    let (code, stdout, stderr) = revalidate(root, &bin, 5007, &document);
    assert_ne!(code, Some(0), "{stderr}");
    assert!(
        reason_codes(&stdout).iter().any(|c| c == "receipt_invalid"),
        "{stdout}"
    );
    let message = first_reason(&stdout)["message"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        message.contains("other/place") && message.contains("acme/widget"),
        "the refusal names both repositories: {stdout}"
    );
    assert_eq!(mutations(root), [] as [String; 0], "{stdout}");
}

#[cfg(unix)]
#[test]
fn an_unrelated_advisory_edit_keeps_the_receipt_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5004);
    let document = issue_receipt(root, &bin, 5004);

    // Advisory content: a comment in the overlay the policy is declared in, and
    // a skill document. Neither is an enforcement input, so neither may
    // invalidate a decision that still describes the same required rules.
    let policy = root.join("plans/pr-merge-policy.toml");
    let text = std::fs::read_to_string(&policy).unwrap();
    std::fs::write(
        &policy,
        format!("# reviewed by the maintainers on 2026-12-28\n{text}"),
    )
    .unwrap();
    let skill = root.join(".agents/skills/harness/SKILL.md");
    std::fs::create_dir_all(skill.parent().unwrap()).unwrap();
    std::fs::write(&skill, "# advisory guidance\n").unwrap();

    let (code, stdout, stderr) = revalidate(root, &bin, 5004, &document);
    assert_eq!(
        code,
        Some(0),
        "an advisory edit must not void valid evidence: {stderr}\n{stdout}"
    );
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        report["authorization"]["decision"], "MERGE_ALLOWED",
        "{stdout}"
    );
    assert!(reason_codes(&stdout).is_empty(), "{stdout}");
    assert_eq!(mutations(root), [] as [String; 0], "{stdout}");
}

#[cfg(unix)]
#[test]
fn a_failed_lookup_writes_nothing_and_names_the_next_step() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5005);
    let document = issue_receipt(root, &bin, 5005);

    // The state cannot be re-read, so the snapshot is incomplete and no
    // receipt can describe it.
    std::fs::write(root.join("fail_api"), "x").unwrap();

    let (code, stdout, stderr) = revalidate(root, &bin, 5005, &document);
    assert_ne!(code, Some(0), "{stderr}");
    assert_eq!(
        code,
        Some(2),
        "an unavailable state is UNKNOWN (exit 2), never a pass: {stderr}"
    );
    assert_eq!(mutations(root), [] as [String; 0], "{stdout}");
}

/// Reads one receipt field out of a stored report document.
#[cfg(unix)]
fn receipt_field(document: &str, field: &str) -> Value {
    let report: Value = serde_json::from_str(document).unwrap();
    receipt_field_of(&report, field)
}

/// Reads one receipt field out of a parsed report.
#[cfg(unix)]
fn receipt_field_of(report: &Value, field: &str) -> Value {
    report["authorization"]["receipt"][field].clone()
}

/// Adds `audit` to the required contexts, coherently, everywhere they are
/// declared.
///
/// The overlay, the ruleset detail, the branch rules and the check set all move
/// together, which is what makes this a *policy change* rather than drift: the
/// decision still passes, the policy that decided it is a different one.
#[cfg(unix)]
fn require_audit(root: &Path) {
    let policy = root.join("plans/pr-merge-policy.toml");
    let text = std::fs::read_to_string(&policy).unwrap();
    let anchor = "  { context = \"semver\", integration_id = 15368 },";
    assert!(text.contains(anchor), "fixture anchor moved: {text}");
    std::fs::write(
        &policy,
        text.replace(
            anchor,
            &format!("{anchor}\n  {{ context = \"audit\", integration_id = 15368 }},"),
        ),
    )
    .unwrap();

    let detail_path = root.join("ruleset_detail.json");
    let mut detail: Value =
        serde_json::from_str(&std::fs::read_to_string(&detail_path).unwrap()).unwrap();
    for rule in detail["rules"].as_array_mut().unwrap() {
        if rule["type"] == "required_status_checks" {
            rule["parameters"]["required_status_checks"]
                .as_array_mut()
                .unwrap()
                .push(json!({ "context": "audit", "integration_id": 15368 }));
        }
    }
    std::fs::write(&detail_path, detail.to_string()).unwrap();

    let branch_rules = root.join("branch_rules.json");
    let mut rules: Value =
        serde_json::from_str(&std::fs::read_to_string(&branch_rules).unwrap()).unwrap();
    for rule in rules.as_array_mut().unwrap() {
        if rule["type"] == "required_status_checks" {
            rule["parameters"]["required_status_checks"]
                .as_array_mut()
                .unwrap()
                .push(json!({ "context": "audit", "integration_id": 15368 }));
        }
    }
    std::fs::write(&branch_rules, rules.to_string()).unwrap();

    let checks = root.join("check_runs.json");
    let mut page: Value = serde_json::from_str(&std::fs::read_to_string(&checks).unwrap()).unwrap();
    page["total_count"] = json!(page["total_count"].as_u64().unwrap() + 1);
    page["check_runs"].as_array_mut().unwrap().push(json!({
        "id": 4,
        "name": "audit",
        "status": "completed",
        "conclusion": "success",
        "app": { "id": 15368, "slug": "github-actions" }
    }));
    std::fs::write(&checks, page.to_string()).unwrap();
}

#[cfg(unix)]
#[test]
fn the_head_sha_of_the_fixture_is_the_one_the_receipt_records() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5006);
    let document = issue_receipt(root, &bin, 5006);
    assert_eq!(
        receipt_field(&document, "head_ref_oid"),
        json!(HEAD),
        "the receipt records the head it judged"
    );
}

#[cfg(unix)]
#[test]
fn same_commit_on_another_head_ref_cannot_reuse_the_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = ready_pr(root, 5007);
    let document = issue_receipt(root, &bin, 5007);
    write_view(root, 5007, &json!({ "headRefName": "other-topic" }));
    let (code, stdout, stderr) = revalidate(root, &bin, 5007, &document);
    assert_eq!(code, Some(2), "{stderr} {stdout}");
    assert_eq!(first_reason(&stdout)["code"], "receipt_changed", "{stdout}");
    assert_eq!(mutations(root), [] as [String; 0]);
}
