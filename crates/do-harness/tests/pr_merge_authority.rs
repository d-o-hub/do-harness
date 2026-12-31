//! Exercise the real merge boundary against a recording provider (#891, #880).
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod support;
use serde_json::{Value, json};
use std::{fs, path::Path};
use support::pr_readiness::run_pr_without_policy;
use support::pr_readiness_fixtures::ruleset_checks;
use support::pr_sweep::{
    HEAD, mutations, one_pr_list, run_sweep, setup, write_pr_list, write_view,
};

fn replace(root: &Path, file: &str, old: &str, new: &str) {
    let path = root.join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(old));
    fs::write(path, text.replace(old, new)).unwrap();
}

const POLICY: &str = "plans/pr-merge-policy.toml";

fn configure(root: &Path, local: Option<u32>, host: u32, decision: &str) {
    write_pr_list(root, &one_pr_list(2));
    write_view(root, 2, &json!({"reviewDecision":decision}));
    if let Some(count) = local {
        replace(
            root,
            POLICY,
            "required_approving_review_count = 0",
            &format!("required_approving_review_count = {count}"),
        );
    } else {
        fs::remove_file(root.join(POLICY)).unwrap();
    }
    replace(
        root,
        "ruleset_detail.json",
        r#""required_approving_review_count": 0"#,
        &format!(r#""required_approving_review_count": {host}"#),
    );
    replace(
        root,
        "branch_rules.json",
        r#""allowed_merge_methods""#,
        &format!(r#""required_approving_review_count":{host},"allowed_merge_methods""#),
    );
}

fn sweep(root: &Path, bin: &Path, execute: bool) -> Value {
    let mut args = vec![
        "pr",
        "sweep",
        "--pr",
        "2",
        "--format",
        "json",
        "--author-policy",
        "owned-or-external-green",
    ];
    if execute {
        args.extend(["--execute", "--merge"]);
    } else {
        args.push("--dry-run");
    }
    let (code, stdout, stderr) = run_sweep(root, bin, &args);
    assert_eq!(code, Some(0), "{stderr} {stdout}");
    serde_json::from_str::<Value>(&stdout).unwrap()["prs"][0].clone()
}

#[test]
fn eligibility_never_overrides_review_authority() {
    for (local, host, decision, reason) in [
        (Some(1), 0, "APPROVED", "policy_drift"),
        (Some(0), 1, "APPROVED", "policy_drift"),
        (Some(1), 1, "", "approval_unavailable"),
        (None, 1, "", "approval_unavailable"),
        (Some(0), 0, "REVIEW_REQUIRED", "review_required"),
        (Some(1), 1, "REVIEW_REQUIRED", "review_required"),
    ] {
        let (dir, bin) = setup();
        let root = dir.path();
        configure(root, local, host, decision);
        let pr = sweep(root, &bin, true);
        assert!(mutations(root).is_empty(), "{pr}");
        let refusal = &pr["reasons"][0];
        assert_eq!(refusal["code"], reason, "{pr}");
        assert!(refusal["next_step"].is_string(), "{pr}");
        if reason == "policy_drift" {
            let message = refusal["message"].as_str().unwrap();
            assert!(
                message.contains(POLICY)
                    && message.contains("server reports")
                    && message.contains("stricter minimum"),
                "{message}"
            );
        }
    }
}

#[test]
fn local_reviewer_names_and_unverified_sensors_do_not_authorize() {
    for reason in [
        "policy_drift",
        "required_check_missing",
        "required_check_app_mismatch",
    ] {
        let (dir, bin) = setup();
        let root = dir.path();
        configure(root, Some(1), 1, "APPROVED");
        if reason == "policy_drift" {
            replace(
                root,
                POLICY,
                "required_reviewers = []",
                r#"required_reviewers = ["maintainer"]"#,
            );
        } else {
            fs::create_dir_all(root.join(".git/pr-triage")).unwrap();
            fs::write(
                root.join(".git/pr-triage/checks-policy.toml"),
                "required = []",
            )
            .unwrap();
            ruleset_checks(root, 42);
            if reason == "required_check_missing" {
                replace(root, "check_runs.json", "pr-required", "optional");
            }
        }
        let pr = sweep(root, &bin, true);
        assert!(mutations(root).is_empty(), "{pr}");
        assert!(
            pr["reasons"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["code"] == reason),
            "{pr}"
        );
    }
}

#[test]
fn approved_head_merges_once_only_in_execute_mode() {
    let (dir, bin) = setup();
    let root = dir.path();
    configure(root, Some(1), 1, "APPROVED");
    sweep(root, &bin, false);
    assert_eq!(mutations(root), [] as [String; 0]);
    let pr = sweep(root, &bin, true);
    assert_eq!(pr["outcome"], "merged", "{pr}");
    assert_eq!(
        mutations(root),
        [format!("pr merge 2 --squash --match-head-commit {HEAD}")]
    );
}

#[test]
fn review_withdrawn_during_collection_invalidates_the_snapshot() {
    let (dir, bin) = setup();
    let root = dir.path();
    configure(root, Some(1), 1, "APPROVED");
    fs::write(
        root.join("view_hook.sh"),
        r#"
if [ -f "$MOCK_DIR/seen" ]; then
    sed 's/APPROVED/REVIEW_REQUIRED/' "$MOCK_DIR/view_2.json"
    exit 0
fi
touch "$MOCK_DIR/seen"
"#,
    )
    .unwrap();
    let (code, out, _) =
        run_pr_without_policy(root, &bin, &["pr", "ready", "2", "--format", "json"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("review_required"), "{out}");
    assert_eq!(mutations(root), [] as [String; 0]);
}

#[test]
fn missing_approval_diagnostics() {
    let (dir, bin) = setup();
    let root = dir.path();
    configure(root, Some(1), 1, "");
    let message =
        "plans/pr-merge-policy.toml requires 1 approval(s), but GitHub did not confirm APPROVED";
    let next = "obtain the required GitHub reviews for this head and rerun `do-harness pr ready`";
    for format in ["text", "json"] {
        let (code, out, err) =
            run_pr_without_policy(root, &bin, &["pr", "ready", "2", "--format", format]);
        assert_eq!(code, Some(2), "{out} {err}");
        if format == "text" {
            assert!(out.ends_with(&format!("authorization reasons:\n  - [approval_unavailable] {message}\n    next: {next}\n")),"{out}");
        } else {
            let report: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(
                report["authorization"]["reasons"],
                json!([{"code":"approval_unavailable","message":message,"next_step":next}])
            );
            assert!(report["authorization"]["receipt"].is_null());
        }
    }
}

#[test]
fn provider_rejects_a_concurrent_push_after_the_last_read() {
    use support::pr_sweep::{UPDATED_HEAD, standard_gh_extra, write_gh_extra};
    let (dir, bin) = setup();
    let root = dir.path();
    configure(root, Some(1), 1, "APPROVED");
    // Simulate the server comparing the submitted SHA with its current head.
    let precondition = format!(
        r#"
if [ "$1 $2" = "pr merge" ]; then
    echo "$*" >> "$MOCK_DIR/attempts"
    if [ "$5" = "--match-head-commit" ] && [ "$6" != "{UPDATED_HEAD}" ]; then
        echo 'HTTP 409: head changed' >&2
        exit 1
    fi
fi
"#
    );
    write_gh_extra(root, &(precondition + standard_gh_extra()));
    let pr = sweep(root, &bin, true);
    assert_eq!(pr["reasons"][0]["code"], "merge_refused", "{pr}");
    assert_eq!(
        fs::read_to_string(root.join("attempts")).unwrap(),
        format!("pr merge 2 --squash --match-head-commit {HEAD}\n")
    );
    assert_eq!(mutations(root), [] as [String; 0]);
}

#[test]
fn changed_server_minimum_invalidates_an_approved_receipt_at_fixed_head() {
    let (dir, bin) = setup();
    let root = dir.path();
    configure(root, None, 1, "APPROVED");
    let (code, out, err) =
        run_pr_without_policy(root, &bin, &["pr", "ready", "2", "--format", "json"]);
    assert_eq!(code, Some(0), "{err} {out}");
    let receipt = root.join("receipt.json");
    fs::write(&receipt, out).unwrap();
    replace(
        root,
        "branch_rules.json",
        r#""required_approving_review_count":1"#,
        r#""required_approving_review_count":2"#,
    );
    let (_, out, err) = run_pr_without_policy(
        root,
        &bin,
        &[
            "pr",
            "ready",
            "2",
            "--format",
            "json",
            "--expected-receipt",
            receipt.to_str().unwrap(),
        ],
    );
    assert!(out.contains("receipt_policy_changed"), "{out} {err}");
    assert_eq!(mutations(root), [] as [String; 0]);
}
