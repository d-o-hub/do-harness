//! Caller-identity coverage for the MCP ingress: the caller header feeds
//! policy `caller` rules on the MCP surface exactly as on the flat route.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use serde_json::json;

use super::*;

/// Policy allowing `data.read` only for caller `alice`; any other caller
/// falls through to default deny.
const ALICE_ONLY_POLICY: &str = r#"
version: 1
rules:
  - action: allow
    tool: "data.read"
    caller: "alice"
"#;

/// Policy denying `data.read` for caller `ci`, allowing every other caller.
const CI_DENY_POLICY: &str = r#"
version: 1
rules:
  - action: deny
    tool: "data.read"
    caller: "ci"
  - action: allow
    tool: "data.read"
"#;

fn mediator_with_policy(upstream: &str, policy_yaml: &str) -> Arc<ProxyMediator> {
    let dir = tempfile::tempdir().expect("tempdir");
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(&policy_path, policy_yaml).expect("write policy");
    let config = ProxyConfig {
        bind: "127.0.0.1:0".to_string(),
        upstream: upstream.to_string(),
        agent_id: "test-agent".to_string(),
        audit_log: None,
        upstream_allowlist: vec![],
        allow_private_upstreams: true,
        metrics_token: None,
        ingress_token: None,
        policy_file: Some(policy_path.display().to_string()),
        allowed_origins: crate::default_allowed_origins(),
        audit_required: false,
        grant_key_file: None,
    };
    Arc::new(ProxyMediator::new(config).expect("mediator"))
}

/// A `tools/call` request for `data.read` with an optional caller header.
fn data_read(caller: Option<&str>) -> Request<AxumBody> {
    let mut request = mcp_request(
        "tools/call",
        Some("data.read"),
        &json!({"name": "data.read", "arguments": {}, "_meta": meta()}),
        true,
    );
    if let Some(caller) = caller {
        request.headers_mut().insert(
            "x-do-harness-caller-id",
            axum::http::HeaderValue::from_str(caller).expect("header value"),
        );
    }
    request
}

fn denial_text(value: &Value) -> String {
    value["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test(flavor = "current_thread")]
async fn caller_header_feeds_policy_rules_on_mcp_surface() {
    let upstream = spawn_mock_upstream().await;
    let router = create_router(mediator_with_policy(&upstream.url, CI_DENY_POLICY));

    // The caller header matches the deny rule: tool error, zero upstream calls.
    let response = router
        .clone()
        .oneshot(data_read(Some("ci")))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let value = body_json(response).await;
    assert_eq!(value["result"]["isError"], json!(true));
    assert!(
        denial_text(&value).contains("denied by governance"),
        "{}",
        denial_text(&value)
    );
    assert!(upstream.calls.lock().is_empty());

    // A different caller falls through to the allow rule and is forwarded.
    let response = router
        .oneshot(data_read(Some("alice")))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let value = body_json(response).await;
    assert_eq!(value["result"]["isError"], json!(false));
    assert_eq!(upstream.calls.lock().len(), 1);
}

#[tokio::test(flavor = "current_thread")]
async fn missing_caller_header_is_unnamed_on_mcp_surface() {
    let upstream = spawn_mock_upstream().await;
    let router = create_router(mediator_with_policy(&upstream.url, ALICE_ONLY_POLICY));

    // No header: the call is unnamed, so the alice-only rule does not match
    // and default deny applies — the pre-change behavior.
    let response = router
        .clone()
        .oneshot(data_read(None))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let value = body_json(response).await;
    assert_eq!(value["result"]["isError"], json!(true));
    assert!(upstream.calls.lock().is_empty());

    // The named caller passes the same rule and reaches the upstream.
    let response = router
        .clone()
        .oneshot(data_read(Some("alice")))
        .await
        .expect("response");
    let value = body_json(response).await;
    assert_eq!(value["result"]["isError"], json!(false));
    assert_eq!(upstream.calls.lock().len(), 1);
}

#[tokio::test(flavor = "current_thread")]
async fn empty_caller_header_is_treated_as_unnamed() {
    let upstream = spawn_mock_upstream().await;
    let router = create_router(mediator_with_policy(&upstream.url, ALICE_ONLY_POLICY));

    let response = router.oneshot(data_read(Some(""))).await.expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let value = body_json(response).await;
    assert_eq!(value["result"]["isError"], json!(true));
    assert!(upstream.calls.lock().is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn both_transports_see_the_same_caller_identity() {
    let upstream = spawn_mock_upstream().await;
    let router = create_router(mediator_with_policy(&upstream.url, CI_DENY_POLICY));

    // Flat route with the denied caller: 403 before upstream contact.
    let flat = Request::builder()
        .uri("/mcp/tools/call")
        .method("POST")
        .header("content-type", "application/json")
        .header("x-do-harness-caller-id", "ci")
        .body(AxumBody::from(r#"{"tool":"data.read","params":{}}"#))
        .expect("request");
    let response = router.clone().oneshot(flat).await.expect("response");
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    // MCP surface with the same caller and the same policy: same denial.
    let response = router
        .oneshot(data_read(Some("ci")))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let value = body_json(response).await;
    assert_eq!(value["result"]["isError"], json!(true));
    assert!(upstream.calls.lock().is_empty());
}
