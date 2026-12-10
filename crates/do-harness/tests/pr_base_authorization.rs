//! Acceptance fixtures for `pr update-base` author authorization (#781).
//!
//! `pr sweep` classifies authorship with `is_bot_author`, which honours
//! `GitHub`'s server-declared `is_bot` flag; the update path compared the login
//! against the documented bot name forms only. A release PR authored by
//! `app/github-actions` was therefore sweep-owned and simultaneously refused as
//! `unauthorized`, leaving the automation unable to make mergeable the very PRs
//! it reported as owned.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
use serde_json::{Value, json};
#[cfg(unix)]
use std::path::Path;

#[cfg(unix)]
mod support;
#[cfg(unix)]
use support::update_base::fake_gh_router;

#[cfg(unix)]
const HEAD: &str = "2222222222222222222222222222222222222222";
#[cfg(unix)]
const BASE: &str = "1111111111111111111111111111111111111111";

/// A PR view with the ancestry already reconciled, so only the author decides
/// eligibility.
#[cfg(unix)]
fn write_view(root: &Path, pr: u64, author: &Value) {
    let view = json!({
        "number": pr,
        "baseRefName": "main",
        "baseRefOid": BASE,
        "headRefName": "release/v0.4.0",
        "headRefOid": HEAD,
        "mergeStateStatus": "CLEAN",
        "mergeable": "MERGEABLE",
        "autoMergeRequest": null,
        "reviewDecision": "",
        "state": "OPEN",
        "isDraft": false,
        "labels": [],
        "headRepository": { "nameWithOwner": "acme/widget" },
        "author": author
    });
    std::fs::write(root.join("view.json"), view.to_string()).unwrap();
}

#[cfg(unix)]
fn run_update(root: &Path, bin: &Path, pr: u64) -> (Option<i32>, String, String) {
    let path = std::env::var("PATH").unwrap_or_default();
    let number = pr.to_string();
    let output = support::harness(root)
        .args(["pr", "update-base", &number, "--format", "json"])
        .env("PATH", format!("{}:{path}", bin.display()))
        .output()
        .expect("spawn do-harness");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The regression: an App head names no `[bot]` suffix, so only the server flag
/// proves it is a bot — and the sweep already relies on that flag.
#[cfg(unix)]
#[test]
fn app_authored_head_is_eligible() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);
    write_view(
        root,
        4301,
        &json!({ "login": "app/github-actions", "is_bot": true }),
    );

    let (code, stdout, stderr) = run_update(root, &bin, 4301);
    assert_eq!(
        code,
        Some(0),
        "an owned App head must be readable: {stderr}"
    );
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(report["eligibility"]["eligible"], true, "{stdout}");
    assert_eq!(report["eligibility"]["reason"], Value::Null);
    assert_eq!(report["executed"], false, "a dry run mutates nothing");
}

/// A head whose author proves nothing is still refused, not guessed.
#[cfg(unix)]
#[test]
fn an_unproven_head_stays_unauthorized() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);
    write_view(root, 4302, &json!({ "login": "octocat", "is_bot": false }));

    let (code, stdout, stderr) = run_update(root, &bin, 4302);
    assert_eq!(code, Some(0), "the report is still readable: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(report["eligibility"]["eligible"], false, "{stdout}");
    assert_eq!(report["eligibility"]["reason"], "unauthorized");
}

/// An omitted author is an unknown identity, never an implicit authorization.
#[cfg(unix)]
#[test]
fn a_missing_author_is_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);
    write_view(root, 4303, &Value::Null);

    let (code, stdout, stderr) = run_update(root, &bin, 4303);
    assert_eq!(code, Some(0), "the report is still readable: {stderr}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(report["eligibility"]["eligible"], false, "{stdout}");
    assert_eq!(report["eligibility"]["reason"], "identity_unknown");
}
