//! `audit_required` on the MCP route: an allowed `tools/call` is refused when
//! its audit write fails, and never reaches the upstream.

use super::*;

/// Proxy over a healthy audit log, with a directory dropped onto the log path
/// afterwards so every append fails.
async fn broken_log_router(
    audit_required: bool,
) -> (axum::Router, MockUpstream, tempfile::TempDir) {
    let upstream = spawn_mock_upstream().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let log = dir.path().join("audit.jsonl");
    let config = ProxyConfig {
        bind: "127.0.0.1:0".to_string(),
        upstream: upstream.url.clone(),
        agent_id: "test-agent".to_string(),
        audit_log: Some(log.display().to_string()),
        upstream_allowlist: vec![],
        allow_private_upstreams: true,
        metrics_token: None,
        ingress_token: None,
        policy_file: None,
        allowed_origins: crate::default_allowed_origins(),
        audit_required,
    };
    let mediator = Arc::new(ProxyMediator::new(config).expect("mediator"));
    let audit = AuditLog::open(&log).expect("audit");
    let state = crate::AppState::with_audit(mediator, audit);
    std::fs::create_dir(&log).expect("occupy the log path");
    (create_router_with_state(state), upstream, dir)
}

fn echo_call() -> Request<AxumBody> {
    mcp_request(
        "tools/call",
        Some("echo"),
        &json!({"name": "echo", "arguments": {}, "_meta": meta()}),
        true,
    )
}

#[tokio::test(flavor = "current_thread")]
async fn failed_write_refuses_an_allowed_tools_call() {
    let (router, upstream, _dir) = broken_log_router(true).await;
    let response = router.oneshot(echo_call()).await.expect("response");
    let value = body_json(response).await;
    let message = value["error"]["message"].as_str().unwrap_or_default();
    assert_eq!(message, "audit unavailable; call refused", "{value}");
    assert!(value.get("result").is_none(), "{value}");
    assert!(upstream.calls.lock().is_empty(), "upstream was contacted");
}

#[tokio::test(flavor = "current_thread")]
async fn default_still_forwards_the_tools_call_when_the_write_fails() {
    let (router, upstream, _dir) = broken_log_router(false).await;
    let response = router.oneshot(echo_call()).await.expect("response");
    let value = body_json(response).await;
    assert!(value.get("result").is_some(), "{value}");
    assert_eq!(upstream.calls.lock().len(), 1);
}
