//! Offline fixture and grant tests for the declarative policy engine.
//!
//! A protected call is decided by the same path the transports use
//! ([`authorize`]), with the trusted context a fixture declares and a fixed
//! clock, so an expiry boundary is reproducible.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::McpLikeToolCall;
use crate::grants::{Grant, ProtectedTool, RequestScope};
use serde_json::json;
use std::fs;
use std::path::Path;

fn call(tool: &str, params: Option<serde_json::Value>) -> McpLikeToolCall {
    McpLikeToolCall::new(tool.to_string(), params)
}

fn parse(policy_yaml: &str) -> Policy {
    serde_yaml::from_str(policy_yaml).expect("parse policy")
}

fn write_fixture(dir: &Path, name: &str, content: &str) {
    fs::write(dir.join(name), content).expect("write fixture");
}

/// A policy that protects a merge tool, as a deployment would ship it.
const PROTECTED_POLICY: &str = r#"
version: 1
protected_tools:
  - tool: "repo.merge_pull_request"
    action: "merge"
    repository: "repository"
    resource: "number"
    revision: "sha"
    revision_enforcement: "upstream"
rules:
  - action: deny
    tool: "repo.merge_pull_request"
    params:
      repository: "acme/infrastructure"
    reason: "infrastructure merges need a human"
  - action: allow
    tool: "repo.merge_pull_request"
"#;

fn merge_grant() -> Grant {
    Grant {
        principal: "ci-bot".to_string(),
        request_id: "req-1".to_string(),
        action: "merge".to_string(),
        repository: "acme/widget".to_string(),
        resource: "123".to_string(),
        revision: Some("a1b2c3d".to_string()),
        expires_at: 1_700_000_060,
    }
}

fn merge_request() -> McpLikeToolCall {
    call(
        "repo.merge_pull_request",
        Some(json!({"repository": "acme/widget", "number": 123, "sha": "a1b2c3d"})),
    )
}

#[test]
fn test_policy_parses_and_selects_protected_tools() {
    let policy = parse(PROTECTED_POLICY);
    assert!(policy.protects_tools());
    policy.validate().expect("valid protection");
    assert_eq!(
        policy
            .protected_tool("repo.merge_pull_request")
            .map(ProtectedTool::action_name),
        Some("merge")
    );
    assert!(policy.protected_tool("data.read").is_none());
    let plain = parse("version: 1\n");
    assert!(!plain.protects_tools());
}

/// An unusable mapping fails the load, never a live call.
#[test]
fn test_load_policy_rejects_unusable_protection() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("policy.yaml");
    let cases = [
        (
            "version: 1\nprotected_tools:\n  - tool: t\n    repository: ''\n    resource: b\n",
            "repository",
        ),
        (
            "version: 1\nprotected_tools:\n  - tool: t\n    repository: a\n    resource: b\n    \
             revision: sha\n",
            "no revision_enforcement",
        ),
        (
            "version: 1\nprotected_tools:\n  - tool: t\n    repository: a\n    resource: b\n",
            "",
        ),
        (
            "version: 1\nprotected_tools:\n  - tool: t\n    repository: a\n    resource: b\n    \
             bogus: 1\n",
            "unknown field",
        ),
    ];
    for (yaml, want) in cases {
        fs::write(&path, yaml).expect("write policy");
        match load_policy(&path) {
            Ok(_) => assert_eq!(want, "", "expected a rejection for: {yaml}"),
            Err(err) => assert!(err.to_string().contains(want), "{yaml} -> {err}"),
        }
    }
    let duplicated = "version: 1\nprotected_tools:\n  - tool: t\n    repository: a\n    \
                      resource: b\n  - tool: t\n    repository: a\n    resource: b\n";
    fs::write(&path, duplicated).expect("write policy");
    let err = load_policy(&path).expect_err("duplicate mapping");
    assert!(err.to_string().contains("declared twice"), "{err}");
}

/// The same call, the same verified grant, one outcome: the policy rules first,
/// then the grant binding, whichever caller asks.
#[test]
fn test_authorize_binds_a_grant_and_respects_rule_precedence() {
    let policy = parse(PROTECTED_POLICY);
    policy.validate().expect("valid protection");
    let request = merge_request();
    let scoped = RequestScope::from_grant(&request, merge_grant(), 1_700_000_000);
    assert_eq!(
        authorize(Some(&policy), &request, &scoped),
        PolicyDecision::Allow
    );
    // No policy at all: the code-embedded defaults still apply.
    assert_eq!(authorize(None, &request, &scoped), PolicyDecision::Allow);
    // No trusted context: a protected call fails closed even with a policy
    // allow rule in front of it.
    assert_eq!(
        authorize(
            Some(&policy),
            &request,
            &RequestScope::without_grant(&request)
        ),
        PolicyDecision::Deny {
            reason: "grant missing".to_string()
        }
    );
    // A rule's deny is final, and a perfect grant cannot lift it.
    let denied_request = call(
        "repo.merge_pull_request",
        Some(json!({"repository": "acme/infrastructure", "number": 1, "sha": "a1b2c3d"})),
    );
    let denied_grant = Grant {
        repository: "acme/infrastructure".to_string(),
        resource: "1".to_string(),
        ..merge_grant()
    };
    let denied_scope = RequestScope::from_grant(&denied_request, denied_grant, 1_700_000_000);
    assert_eq!(
        authorize(Some(&policy), &denied_request, &denied_scope),
        PolicyDecision::Deny {
            reason: "infrastructure merges need a human".to_string()
        }
    );
}

#[test]
fn test_run_fixtures_pins_the_clock_and_the_expected_reason() {
    let policy_dir = tempfile::tempdir().expect("tempdir");
    let policy_path = policy_dir.path().join("policy.yaml");
    fs::write(&policy_path, PROTECTED_POLICY).expect("write policy");
    let fx = tempfile::tempdir().expect("tempdir");
    write_fixture(
        fx.path(),
        "grant.yaml",
        r#"
name: granted
now: 1700000000
grant:
  principal: ci-bot
  request_id: req-1
  action: merge
  repository: acme/widget
  resource: "123"
  revision: a1b2c3d
  expires_at: 1700000060
request:
  tool: repo.merge_pull_request
  params: {repository: acme/widget, number: 123, sha: a1b2c3d}
expected: allow
"#,
    );
    let summary = run_fixtures(&policy_path, fx.path()).expect("run");
    assert_eq!(summary.failures, Vec::<String>::new());

    // A grant fixture without the clock cannot judge its expiry.
    write_fixture(
        fx.path(),
        "no-clock.yaml",
        r#"
grant:
  principal: ci-bot
  request_id: req-1
  action: merge
  repository: acme/widget
  resource: "123"
  revision: a1b2c3d
  expires_at: 1700000060
request:
  tool: repo.merge_pull_request
  params: {repository: acme/widget, number: 123, sha: a1b2c3d}
expected: allow
"#,
    );
    let summary = run_fixtures(&policy_path, fx.path()).expect("run");
    assert_eq!(summary.passed, 1);
    assert_eq!(summary.failures.len(), 1);
    assert!(
        summary.failures[0].contains("evaluation clock"),
        "{}",
        summary.failures[0]
    );
    // A pinned reason that does not match is a failure, not a pass.
    fs::remove_file(fx.path().join("no-clock.yaml")).expect("remove");
    write_fixture(
        fx.path(),
        "wrong-reason.yaml",
        r#"
now: 1700000000
grant:
  principal: ci-bot
  request_id: req-1
  action: merge
  repository: acme/widget
  resource: "123"
  revision: a1b2c3d
  expires_at: 1700000060
request:
  tool: repo.merge_pull_request
  params: {repository: acme/other, number: 123, sha: a1b2c3d}
expected: deny
reason: grant expired
"#,
    );
    let summary = run_fixtures(&policy_path, fx.path()).expect("run");
    assert_eq!(summary.passed, 1);
    assert_eq!(summary.failures.len(), 1);
    assert!(
        summary.failures[0].contains("grant scope mismatch: repository"),
        "{}",
        summary.failures[0]
    );
}
