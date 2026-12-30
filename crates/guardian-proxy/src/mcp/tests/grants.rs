//! MCP-surface tests for request-scoped grant enforcement.
//!
//! The transports share one decision path, so the same verified grant and the
//! same call must yield the same authorization outcome whether they arrive over
//! `/mcp` or the deprecated flat route.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use axum::body::Body as AxumBody;
use axum::http::{HeaderName, HeaderValue, Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::grants::{
    GRANT_CONFLICTING, GRANT_HEADER, GRANT_MISSING, GRANT_PRINCIPAL_REJECTED, Grant,
    REQUEST_ID_HEADER,
};
use crate::test_support::{MergeUpstream, spawn_merge_upstream};

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";
const HEAD: &str = "a1b2c3d";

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
    tool: "repo.merge_pull_request"
"#;

/// One MCP proxy over the merge upstream, with its policy and key files alive.
struct Fixture {
    router: axum::Router,
    upstream: MergeUpstream,
    _policy_dir: tempfile::TempDir,
}

async fn fixture() -> Fixture {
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
        allowed_origins: crate::default_allowed_origins(),
        audit_required: false,
        grant_key_file: Some(key_path.display().to_string()),
    };
    let mediator = Arc::new(ProxyMediator::new(config).expect("mediator"));
    Fixture {
        router: create_router(mediator),
        upstream,
        _policy_dir: policy_dir,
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

fn merge_arguments(sha: &str) -> Value {
    json!({
        "name": "repo.merge_pull_request",
        "arguments": {"repository": "acme/widget", "number": 123, "sha": sha},
        "_meta": meta(),
    })
}

fn with_headers(mut request: Request<AxumBody>, headers: &[(&str, &str)]) -> Request<AxumBody> {
    for (name, value) in headers {
        request.headers_mut().insert(
            HeaderName::from_bytes(name.as_bytes()).expect("header name"),
            HeaderValue::from_str(value).expect("header value"),
        );
    }
    request
}

/// True when the JSON-RPC body carries this tool error text.
fn has_tool_error(value: &Value, needle: &str) -> bool {
    value["result"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| block["text"].as_str())
        .any(|text| text.contains(needle))
}

#[tokio::test(flavor = "current_thread")]
async fn the_same_grant_and_call_authorize_identically_on_both_transports() {
    let fixture = fixture().await;
    let signed = grant().sign(KEY).expect("sign");

    let flat = fixture
        .router
        .clone()
        .oneshot(with_headers(
            Request::builder()
                .uri("/mcp/tools/call")
                .method("POST")
                .header("content-type", "application/json")
                .body(AxumBody::from(
                    json!({
                        "tool": "repo.merge_pull_request",
                        "params": {"repository": "acme/widget", "number": 123, "sha": HEAD},
                    })
                    .to_string(),
                ))
                .expect("request"),
            &[(GRANT_HEADER, signed.as_str())],
        ))
        .await
        .expect("response");
    let mcp = fixture
        .router
        .clone()
        .oneshot(with_headers(
            mcp_request(
                "tools/call",
                Some("repo.merge_pull_request"),
                &merge_arguments(HEAD),
                true,
            ),
            &[(GRANT_HEADER, signed.as_str())],
        ))
        .await
        .expect("response");

    // Neither transport denies, and both forwarded the same approved scope.
    assert_eq!(flat.status(), StatusCode::OK);
    assert_eq!(mcp.status(), StatusCode::OK);
    let mcp_body = body_json(mcp).await;
    assert!(mcp_body["result"]["isError"] == json!(false), "{mcp_body}");
    assert_eq!(fixture.upstream.call_count(), 2);
    let calls = fixture.upstream.calls.lock();
    assert_eq!(calls[0]["params"]["sha"], json!(HEAD));
    assert_eq!(calls[1]["params"]["arguments"]["sha"], json!(HEAD));
    assert_eq!(fixture.upstream.merged.lock().len(), 2);
}

#[tokio::test(flavor = "current_thread")]
async fn an_mcp_protected_call_without_a_grant_is_denied_before_the_upstream() {
    let fixture = fixture().await;
    let response = fixture
        .router
        .clone()
        .oneshot(mcp_request(
            "tools/call",
            Some("repo.merge_pull_request"),
            &merge_arguments(HEAD),
            true,
        ))
        .await
        .expect("response");
    let body = body_json(response).await;
    assert!(has_tool_error(&body, GRANT_MISSING), "{body}");
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn the_caller_header_cannot_satisfy_an_mcp_grant() {
    let fixture = fixture().await;
    let response = fixture
        .router
        .clone()
        .oneshot(with_headers(
            mcp_request(
                "tools/call",
                Some("repo.merge_pull_request"),
                &merge_arguments(HEAD),
                true,
            ),
            &[(crate::server::CALLER_HEADER, "ci-bot")],
        ))
        .await
        .expect("response");
    let body = body_json(response).await;
    assert!(has_tool_error(&body, GRANT_MISSING), "{body}");
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn an_mcp_call_for_another_revision_is_denied_before_the_upstream() {
    let fixture = fixture().await;
    let signed = grant().sign(KEY).expect("sign");
    let response = fixture
        .router
        .clone()
        .oneshot(with_headers(
            mcp_request(
                "tools/call",
                Some("repo.merge_pull_request"),
                &merge_arguments("ffffffff"),
                true,
            ),
            &[(GRANT_HEADER, signed.as_str())],
        ))
        .await
        .expect("response");
    let body = body_json(response).await;
    assert!(
        has_tool_error(&body, "grant scope mismatch: revision"),
        "{body}"
    );
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn a_stale_head_is_refused_upstream_on_the_mcp_surface() {
    let fixture = fixture().await;
    let signed = grant().sign(KEY).expect("sign");
    fixture.upstream.move_head("ffffffff");
    let response = fixture
        .router
        .clone()
        .oneshot(with_headers(
            mcp_request(
                "tools/call",
                Some("repo.merge_pull_request"),
                &merge_arguments(HEAD),
                true,
            ),
            &[(GRANT_HEADER, signed.as_str())],
        ))
        .await
        .expect("response");
    // The call was forwarded once and the upstream refused to mutate.
    assert_eq!(fixture.upstream.call_count(), 1);
    assert!(fixture.upstream.merged.lock().is_empty());
    let body = body_json(response).await;
    assert!(body.get("error").is_some(), "{body}");
}

#[tokio::test(flavor = "current_thread")]
async fn the_mcp_surface_binds_the_principal_and_the_request_id() {
    let fixture = fixture().await;
    let signed = grant().sign(KEY).expect("sign");
    let call = || {
        mcp_request(
            "tools/call",
            Some("repo.merge_pull_request"),
            &merge_arguments(HEAD),
            true,
        )
    };

    // A grant for a principal this deployment does not accept is denied.
    let foreign = Grant {
        principal: "intern-bot".to_string(),
        ..grant()
    }
    .sign(KEY)
    .expect("sign");
    let body = body_json(
        fixture
            .router
            .clone()
            .oneshot(with_headers(call(), &[(GRANT_HEADER, foreign.as_str())]))
            .await
            .expect("response"),
    )
    .await;
    assert!(has_tool_error(&body, GRANT_PRINCIPAL_REJECTED), "{body}");

    // A grant paired with another request is a conflict, and an agreeing id
    // forwards exactly once.
    let body = body_json(
        fixture
            .router
            .clone()
            .oneshot(with_headers(
                call(),
                &[
                    (GRANT_HEADER, signed.as_str()),
                    (REQUEST_ID_HEADER, "req-2"),
                ],
            ))
            .await
            .expect("response"),
    )
    .await;
    assert!(has_tool_error(&body, GRANT_CONFLICTING), "{body}");
    assert_eq!(fixture.upstream.call_count(), 0);

    let body = body_json(
        fixture
            .router
            .clone()
            .oneshot(with_headers(
                call(),
                &[
                    (GRANT_HEADER, signed.as_str()),
                    (REQUEST_ID_HEADER, "req-1"),
                ],
            ))
            .await
            .expect("response"),
    )
    .await;
    assert_eq!(body["result"]["isError"], json!(false), "{body}");
    assert_eq!(fixture.upstream.call_count(), 1);
}
