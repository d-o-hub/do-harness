//! Flat-route tests for request-scoped grant enforcement over HTTP.
//!
//! Each case names what it proves: a granted merge forwards once at the
//! approved scope, and every way the scope or the context can differ denies
//! without a single upstream call.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use axum::body::Body as AxumBody;
use axum::http::{Request as HttpRequest, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::grants::{
    GRANT_CONFLICTING, GRANT_EXPIRED, GRANT_HEADER, GRANT_MISSING, GRANT_PRINCIPAL_REJECTED, Grant,
    REQUEST_ID_HEADER,
};
use crate::test_support::{MergeUpstream, spawn_merge_upstream};

/// Shared key the test signs grants with.
const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

/// The approved head revision every granted case names.
const HEAD: &str = "a1b2c3d";

/// A policy that protects the merge tool and allows it in general.
const PROTECTED_POLICY: &str = r#"
version: 1
protected_tools:
  - tool: "repo.merge_pull_request"
    action: "merge"
    principal: "ci-*"
    repository: "repository"
    resource: "number"
    revision: "sha"
    revision_enforcement: "upstream"
rules:
  - action: allow
    tool: "data.read"
  - action: deny
    tool: "repo.merge_pull_request"
    params:
      repository: "acme/infrastructure"
    reason: "infrastructure merges need a human"
  - action: allow
    tool: "repo.merge_pull_request"
"#;

/// One proxy under test plus everything it needs to stay alive.
struct Fixture {
    router: axum::Router,
    upstream: MergeUpstream,
    audit: Option<std::path::PathBuf>,
    _policy_dir: tempfile::TempDir,
    _audit_dir: Option<tempfile::TempDir>,
}

/// Builds a proxy over `upstream`, optionally with an audit log.
async fn fixture_with_audit(audit: bool) -> Fixture {
    let upstream = spawn_merge_upstream(HEAD).await;
    let policy_dir = tempfile::tempdir().expect("tempdir");
    let policy_path = policy_dir.path().join("policy.yaml");
    std::fs::write(&policy_path, PROTECTED_POLICY).expect("write policy");
    let key_path = policy_dir.path().join("grant.key");
    std::fs::write(&key_path, KEY).expect("write key");
    let config = ProxyConfig {
        bind: "127.0.0.1:0".to_string(),
        upstream: upstream.url.clone(),
        agent_id: "test-agent".to_string(),
        audit_log: None,
        upstream_allowlist: vec![],
        allow_private_upstreams: true,
        metrics_token: None,
        ingress_token: None,
        policy_file: Some(policy_path.display().to_string()),
        allowed_origins: vec![],
        audit_required: false,
        grant_key_file: Some(key_path.display().to_string()),
    };
    let mediator = Arc::new(ProxyMediator::new(config).expect("mediator"));
    let (router, audit_path, audit_dir) = if audit {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("audit.jsonl");
        let log = AuditLog::open(&path).expect("audit");
        (
            create_router_with_audit(mediator, log),
            Some(path),
            Some(dir),
        )
    } else {
        (create_router(mediator), None, None)
    };
    Fixture {
        router,
        upstream,
        audit: audit_path,
        _policy_dir: policy_dir,
        _audit_dir: audit_dir,
    }
}

fn grant() -> Grant {
    Grant {
        principal: "ci-bot".to_string(),
        request_id: "req-1".to_string(),
        action: "merge".to_string(),
        repository: "acme/widget".to_string(),
        resource: "123".to_string(),
        revision: Some(HEAD.to_string()),
        expires_at: 4_000_000_000,
    }
}

fn token(grant: &Grant) -> String {
    grant.sign(KEY).expect("sign")
}

fn merge_body(repository: &str, number: i64, sha: &str) -> String {
    json!({
        "tool": "repo.merge_pull_request",
        "params": {"repository": repository, "number": number, "sha": sha},
    })
    .to_string()
}

async fn post_tool_call(
    router: &axum::Router,
    body: String,
    headers: &[(&str, &str)],
) -> axum::response::Response {
    let mut request = HttpRequest::builder()
        .uri("/mcp/tools/call")
        .method("POST")
        .header("content-type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    router
        .clone()
        .oneshot(request.body(AxumBody::from(body)).expect("request"))
        .await
        .expect("response")
}

/// The denial reason an error response carries.
async fn denial_reason(response: axum::response::Response) -> String {
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("json");
    body["error"].as_str().expect("reason").to_string()
}

#[tokio::test(flavor = "current_thread")]
async fn granted_merge_forwards_exactly_once_at_the_approved_scope() {
    let fixture = fixture_with_audit(false).await;
    let grant = grant();
    let response = post_tool_call(
        &fixture.router,
        merge_body("acme/widget", 123, HEAD),
        &[(GRANT_HEADER, token(&grant).as_str())],
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(fixture.upstream.call_count(), 1);
    assert_eq!(
        fixture.upstream.merged.lock().as_slice(),
        [HEAD.to_string()]
    );
    let forwarded = fixture.upstream.calls.lock()[0].clone();
    assert_eq!(forwarded["params"]["repository"], json!("acme/widget"));
    assert_eq!(forwarded["params"]["number"], json!(123));
    assert_eq!(forwarded["params"]["sha"], json!(HEAD));
    let correlation = response
        .headers()
        .get(crate::grants::CORRELATION_HEADER)
        .and_then(|value| value.to_str().ok())
        .expect("correlation header");
    assert_eq!(correlation.len(), 32);
    assert!(correlation.chars().all(|c| c.is_ascii_hexdigit()));
}

#[tokio::test(flavor = "current_thread")]
async fn a_protected_call_without_a_grant_is_denied_before_the_upstream() {
    let fixture = fixture_with_audit(false).await;
    let reason = denial_reason(
        post_tool_call(&fixture.router, merge_body("acme/widget", 123, HEAD), &[]).await,
    )
    .await;
    assert_eq!(reason, GRANT_MISSING);
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn each_changed_scope_field_denies_with_zero_upstream_calls() {
    let fixture = fixture_with_audit(false).await;
    let approved = grant();
    let cases = [
        (
            merge_body("acme/other", 123, HEAD),
            grant(),
            "grant scope mismatch: repository",
        ),
        (
            merge_body("acme/widget", 124, HEAD),
            grant(),
            "grant scope mismatch: resource",
        ),
        (
            merge_body("acme/widget", 123, "ffffffff"),
            grant(),
            "grant scope mismatch: revision",
        ),
        (
            merge_body("acme/widget", 123, HEAD),
            Grant {
                action: "close".to_string(),
                ..approved.clone()
            },
            "grant scope mismatch: action",
        ),
    ];
    for (body, issued, want) in cases {
        let reason = denial_reason(
            post_tool_call(
                &fixture.router,
                body,
                &[(GRANT_HEADER, token(&issued).as_str())],
            )
            .await,
        )
        .await;
        assert_eq!(reason, want);
    }
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn a_spoofed_caller_header_cannot_stand_in_for_a_grant() {
    let fixture = fixture_with_audit(false).await;
    let reason = denial_reason(
        post_tool_call(
            &fixture.router,
            merge_body("acme/widget", 123, HEAD),
            &[(crate::server::CALLER_HEADER, "ci-bot")],
        )
        .await,
    )
    .await;
    assert_eq!(reason, GRANT_MISSING);
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn a_tampered_expired_or_conflicting_grant_is_denied() {
    let fixture = fixture_with_audit(false).await;
    let body = merge_body("acme/widget", 123, HEAD);

    let foreign = grant()
        .sign(b"ffffffffffffffffffffffffffffffff")
        .expect("sign");
    let reason = denial_reason(
        post_tool_call(&fixture.router, body.clone(), &[(GRANT_HEADER, &foreign)]).await,
    )
    .await;
    assert_eq!(reason, "grant signature invalid");

    let expired = token(&Grant {
        expires_at: 1,
        ..grant()
    });
    let reason = denial_reason(
        post_tool_call(&fixture.router, body.clone(), &[(GRANT_HEADER, &expired)]).await,
    )
    .await;
    assert_eq!(reason, GRANT_EXPIRED);

    let malformed = token(&grant()).replace('.', "x");
    let reason = denial_reason(
        post_tool_call(&fixture.router, body.clone(), &[(GRANT_HEADER, &malformed)]).await,
    )
    .await;
    assert_eq!(reason, "grant malformed");

    let first = token(&grant());
    let second = token(&Grant {
        resource: "124".to_string(),
        ..grant()
    });
    let reason = denial_reason(
        post_tool_call(
            &fixture.router,
            body,
            &[(GRANT_HEADER, &first), (GRANT_HEADER, &second)],
        )
        .await,
    )
    .await;
    assert_eq!(reason, "grant context conflict");
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn a_grant_cannot_override_a_policy_deny() {
    let fixture = fixture_with_audit(false).await;
    let denied = Grant {
        repository: "acme/infrastructure".to_string(),
        ..grant()
    };
    let reason = denial_reason(
        post_tool_call(
            &fixture.router,
            merge_body("acme/infrastructure", 123, HEAD),
            &[(GRANT_HEADER, token(&denied).as_str())],
        )
        .await,
    )
    .await;
    assert_eq!(reason, "infrastructure merges need a human");
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn an_unprotected_tool_keeps_its_previous_behaviour() {
    let fixture = fixture_with_audit(false).await;
    // The grant header is inert for a tool no protection covers, and the call
    // is allowed by its rule exactly as before.
    let response = post_tool_call(
        &fixture.router,
        json!({"tool": "data.read", "params": {"path": "/tmp/x"}}).to_string(),
        &[(GRANT_HEADER, token(&grant()).as_str())],
    )
    .await;
    // Not a 403: the call was forwarded. Its status is whatever the upstream
    // answered, which for this mock is its own refusal.
    assert_ne!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(fixture.upstream.call_count(), 1);
    assert_eq!(fixture.upstream.calls.lock()[0]["tool"], json!("data.read"));
}

#[tokio::test(flavor = "current_thread")]
async fn a_head_change_after_approval_is_refused_upstream_and_merges_nothing() {
    let fixture = fixture_with_audit(false).await;
    let approved = grant();
    let signed = token(&approved);
    // The approval names HEAD; the pull request then moves to another revision.
    fixture.upstream.move_head("ffffffff");
    let response = post_tool_call(
        &fixture.router,
        merge_body("acme/widget", 123, HEAD),
        &[(GRANT_HEADER, signed.as_str())],
    )
    .await;
    // The proxy forwards the approved revision once, and the upstream refuses
    // to mutate anything at a revision it no longer holds.
    assert_eq!(fixture.upstream.call_count(), 1);
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert!(fixture.upstream.merged.lock().is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn audit_records_the_decision_without_the_grant_or_the_credential() {
    let fixture = fixture_with_audit(true).await;
    let approved = grant();
    let signed = token(&approved);
    let response = post_tool_call(
        &fixture.router,
        merge_body("acme/widget", 123, HEAD),
        &[(GRANT_HEADER, signed.as_str())],
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let correlation = response
        .headers()
        .get(crate::grants::CORRELATION_HEADER)
        .and_then(|value| value.to_str().ok())
        .expect("correlation header")
        .to_string();

    // A denied call is recorded too, with its own stable reason.
    let denied = grant();
    let denial = denial_reason(
        post_tool_call(
            &fixture.router,
            merge_body("acme/widget", 999, HEAD),
            &[(GRANT_HEADER, token(&denied).as_str())],
        )
        .await,
    )
    .await;
    assert_eq!(denial, "grant scope mismatch: resource");

    let path = fixture.audit.clone().expect("audit path");
    let contents = std::fs::read_to_string(&path).expect("audit file");
    AuditLog::verify(&path).expect("intact chain");
    assert!(contents.contains(&correlation), "{contents}");
    assert!(contents.contains(r#""decision":"allow""#), "{contents}");
    assert!(
        contents.contains(r#""reason":"grant scope mismatch: resource""#),
        "{contents}"
    );
    // Neither the credential nor the grant's identity reaches a new field. The
    // message names the property, never the value: a failing assertion must not
    // print the token, the principal, the request id, or the key.
    let key_text = std::str::from_utf8(KEY).expect("key text");
    for secret in [signed.as_str(), "ci-bot", "req-1", key_text] {
        assert!(
            !contents.contains(secret),
            "the audit ledger must not carry the token, principal, request id or key"
        );
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_protected_deployment_reports_enforcement_on_health() {
    let fixture = fixture_with_audit(false).await;
    let response = fixture
        .router
        .clone()
        .oneshot(
            HttpRequest::builder()
                .uri("/health")
                .body(AxumBody::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(body["grants"], json!("enforced"));
}

mod context;
