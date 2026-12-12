//! `do-harness pr findings --issues create` must never duplicate a finding an
//! existing tracker already owns (#812).

#![allow(clippy::unwrap_used, clippy::expect_used)]
#[cfg(unix)]
use serde_json::{Value, json};
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
mod support;
#[cfg(unix)]
use support::pr_readiness::fake_gh_router;

#[cfg(unix)]
fn write_view(root: &Path, pr: u64, head: &str, base: &str) {
    std::fs::write(
        root.join("view.json"),
        json!({
            "number": pr,
            "baseRefName": "main",
            "baseRefOid": base,
            "headRefOid": head,
            "mergeStateStatus": "CLEAN",
            "mergeable": "MERGEABLE",
            "autoMergeRequest": null
        })
        .to_string(),
    )
    .unwrap();
}

#[cfg(unix)]
fn run_findings(root: &Path, bin: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let path = std::env::var("PATH").unwrap_or_default();
    let output = support::bin::harness()
        .arg("--root")
        .arg(root)
        .arg("pr")
        .arg("findings")
        .args(args)
        .env("PATH", format!("{}:{path}", bin.display()))
        .output()
        .expect("spawn do-harness");

    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[cfg(unix)]
#[test]
fn already_tracked_code_scanning_alert_is_not_re_issued() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);

    write_view(root, 3007, "head_tracked", "base_tracked");

    std::fs::write(
        root.join("check_runs.json"),
        json!({ "total_count": 0, "check_runs": [] }).to_string(),
    )
    .unwrap();

    // Code Scanning already tracks this defect, so the finding carries a
    // tracker URL before issue reconciliation begins.
    std::fs::write(
        root.join("code_scanning_alerts.json"),
        json!([
            {
                "number": 12,
                "rule": {
                    "id": "js/unsafe-html",
                    "severity": "warning",
                    "description": "Unsafe HTML sink"
                },
                "most_recent_instance": {
                    "location": { "path": "src/render.js", "start_line": 9 },
                    "message": { "text": "unsafe html sink" }
                },
                "html_url": "https://github.com/acme/widget/security/code-scanning/12"
            }
        ])
        .to_string(),
    )
    .unwrap();

    let (code, stdout, stderr) = run_findings(
        root,
        &bin,
        &["3007", "--issues", "create", "--format", "json"],
    );
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");

    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["classification"], "PRE_EXISTING");
    assert_eq!(
        findings[0]["issue_url"],
        "https://github.com/acme/widget/security/code-scanning/12"
    );
    assert_eq!(report["untracked_findings"], 0);
    assert_eq!(
        report["issues_created"].as_array().unwrap().len(),
        0,
        "an already tracked finding must not be materialized as a second issue"
    );
    assert!(
        !root.join("created_issues_count.txt").exists(),
        "create mode must issue no request for a tracked finding"
    );
}
