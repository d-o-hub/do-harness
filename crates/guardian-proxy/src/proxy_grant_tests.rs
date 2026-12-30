//! Grant-protection configuration tests for the mediator (`proxy.rs`).
//!
//! Protection and its key are all-or-nothing: every half-configured deployment
//! must refuse startup instead of serving without enforcement.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use serde_json::json;

/// The mediator config these cases start from.
fn test_config() -> ProxyConfig {
    ProxyConfig {
        bind: "127.0.0.1:0".to_string(),
        upstream: "http://127.0.0.1:9000".to_string(),
        agent_id: "test-agent".to_string(),
        audit_log: None,
        upstream_allowlist: vec![],
        allow_private_upstreams: true,
        metrics_token: None,
        ingress_token: None,
        policy_file: None,
        allowed_origins: vec![],
        audit_required: false,
        grant_key_file: None,
    }
}

/// A policy that protects the merge tool, plus the key file deployment needs.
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
  - action: allow
    tool: "repo.merge_pull_request"
"#;

/// Writes `policy` and an optional key file, returning their directory.
fn protection_files(policy: &str, key: Option<&[u8]>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("policy.yaml"), policy).expect("write policy");
    if let Some(key) = key {
        std::fs::write(dir.path().join("grant.key"), key).expect("write key");
    }
    dir
}

/// The startup error a rejected configuration produces.
fn startup_error(config: ProxyConfig) -> String {
    match ProxyMediator::new(config) {
        Ok(_) => panic!("expected the configuration to be rejected"),
        Err(err) => err.to_string(),
    }
}

#[test]
fn test_protected_tools_need_a_grant_key() {
    let dir = protection_files(PROTECTED_POLICY, None);
    let mut cfg = test_config();
    cfg.policy_file = Some(dir.path().join("policy.yaml").display().to_string());
    let err = startup_error(cfg);
    assert!(err.contains("grant_key_file"), "{err}");
}

#[test]
fn test_a_grant_key_without_protected_tools_is_a_config_error() {
    let dir = protection_files("version: 1\n", Some(b"0123456789abcdef0123456789abcdef"));
    let mut cfg = test_config();
    cfg.policy_file = Some(dir.path().join("policy.yaml").display().to_string());
    cfg.grant_key_file = Some(dir.path().join("grant.key").display().to_string());
    let err = startup_error(cfg);
    assert!(err.contains("no protected_tools"), "{err}");
}

#[test]
fn test_a_short_grant_key_fails_the_startup() {
    let dir = protection_files(PROTECTED_POLICY, Some(b"too-short"));
    let mut cfg = test_config();
    cfg.policy_file = Some(dir.path().join("policy.yaml").display().to_string());
    cfg.grant_key_file = Some(dir.path().join("grant.key").display().to_string());
    let err = startup_error(cfg);
    assert!(err.contains("at least"), "{err}");
}

#[test]
fn test_a_missing_grant_key_file_fails_the_startup() {
    let dir = protection_files(PROTECTED_POLICY, None);
    let mut cfg = test_config();
    cfg.policy_file = Some(dir.path().join("policy.yaml").display().to_string());
    cfg.grant_key_file = Some(dir.path().join("absent.key").display().to_string());
    let err = startup_error(cfg);
    assert!(err.contains("grant_key_file"), "{err}");
}

/// Protection on means a protected call fails closed at the decision, and a
/// deployment without protection keeps its previous behaviour.
#[test]
fn test_protection_is_visible_to_and_enforced_by_the_mediator() {
    let dir = protection_files(PROTECTED_POLICY, Some(b"0123456789abcdef0123456789abcdef"));
    let mut cfg = test_config();
    cfg.policy_file = Some(dir.path().join("policy.yaml").display().to_string());
    cfg.grant_key_file = Some(dir.path().join("grant.key").display().to_string());
    let mediator = ProxyMediator::new(cfg).expect("mediator");
    assert!(mediator.protects_tools());
    let call = McpLikeToolCall::new(
        "repo.merge_pull_request",
        Some(json!({"repository": "acme/widget", "number": 123, "sha": "a1b2c3d"})),
    );
    let denied = mediator.decide(&call).expect("decide");
    assert_eq!(
        denied,
        ForwardDecision::Deny {
            reason: crate::grants::GRANT_MISSING.to_string()
        }
    );

    let plain = ProxyMediator::new(test_config()).expect("mediator");
    assert!(!plain.protects_tools());
    assert_eq!(plain.decide(&call).expect("decide"), ForwardDecision::Allow);
}
