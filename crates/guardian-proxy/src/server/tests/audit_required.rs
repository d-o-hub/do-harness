//! `audit_required`: an allowed call is refused when its audit write fails.
//!
//! The append failure is real, not mocked: a directory occupies the log path,
//! so opening it for append fails. Removing the directory is the recovery.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::{AppState, AuditLog};

/// Starts an upstream that counts how many calls reach it.
pub(super) async fn counting_upstream() -> (String, Arc<AtomicUsize>) {
    let hits = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&hits);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind upstream");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let router = Router::new().route(
        "/",
        post(move |Json(payload): Json<Value>| {
            let seen = Arc::clone(&seen);
            async move {
                seen.fetch_add(1, Ordering::SeqCst);
                Json(json!({"echo": payload}))
            }
        }),
    );
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("upstream serve");
    });
    (url, hits)
}

pub(super) struct Fixture {
    pub(super) router: Router,
    pub(super) state: AppState,
    pub(super) log: std::path::PathBuf,
    pub(super) hits: Arc<AtomicUsize>,
    pub(super) _dir: tempfile::TempDir,
}

/// Builds a proxy over a healthy audit log; call [`Fixture::break_log`] to
/// make every later append fail.
pub(super) async fn fixture(audit_required: bool) -> Fixture {
    let (upstream, hits) = counting_upstream().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let log = dir.path().join("audit.jsonl");
    let config = ProxyConfig {
        bind: "127.0.0.1:0".to_string(),
        upstream,
        agent_id: "test-agent".to_string(),
        audit_log: Some(log.display().to_string()),
        upstream_allowlist: vec![],
        allow_private_upstreams: true,
        metrics_token: None,
        ingress_token: None,
        policy_file: None,
        allowed_origins: vec![],
        audit_required,
        grant_key_file: None,
    };
    let mediator = Arc::new(ProxyMediator::new(config).expect("mediator"));
    let audit = AuditLog::open(&log).expect("audit");
    let state = AppState::with_audit(mediator, audit);
    Fixture {
        router: create_router_with_state(state.clone()),
        state,
        log,
        hits,
        _dir: dir,
    }
}

impl Fixture {
    pub(super) fn break_log(&self) {
        std::fs::create_dir(&self.log).expect("occupy the log path");
    }

    pub(super) fn repair_log(&self) {
        std::fs::remove_dir(&self.log).expect("free the log path");
    }

    pub(super) async fn call(&self, tool: &str, params: Value) -> (StatusCode, Value) {
        let body = serde_json::to_string(&json!({"tool": tool, "params": params})).expect("json");
        let req = Request::builder()
            .uri("/mcp/tools/call")
            .method("POST")
            .header("content-type", "application/json")
            .body(AxumBody::from(body))
            .expect("request");
        let resp = self.router.clone().oneshot(req).await.expect("response");
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .expect("bytes");
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    pub(super) async fn health(&self) -> (StatusCode, Value) {
        let req = Request::builder()
            .uri("/health")
            .body(AxumBody::empty())
            .expect("request");
        let resp = self.router.clone().oneshot(req).await.expect("response");
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .expect("bytes");
        (status, serde_json::from_slice(&bytes).expect("json"))
    }

    pub(super) fn upstream_hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

#[tokio::test(flavor = "current_thread")]
async fn healthy_log_forwards_and_records_an_allowed_call() {
    let f = fixture(true).await;
    let (status, body) = f.call("data.read", json!({"path": "/tmp/x"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(f.upstream_hits(), 1);
    AuditLog::verify(&f.log).expect("intact chain");
    let snap = f.state.metrics.snapshot();
    assert_eq!((snap.audit_write_failures, snap.audit_refused), (0, 0));
}

#[tokio::test(flavor = "current_thread")]
async fn failed_write_refuses_an_allowed_call_before_the_upstream() {
    let f = fixture(true).await;
    f.break_log();
    let (status, body) = f.call("data.read", json!({"path": "/tmp/x"})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["error"], json!("audit unavailable; call refused"));
    assert_eq!(
        f.upstream_hits(),
        0,
        "a refused call must not reach upstream"
    );
    let snap = f.state.metrics.snapshot();
    assert_eq!(snap.audit_write_failures, 1);
    assert_eq!(snap.audit_refused, 1);
}

#[tokio::test(flavor = "current_thread")]
async fn refusal_message_leaks_no_path_or_io_detail() {
    let f = fixture(true).await;
    f.break_log();
    let (_, body) = f.call("data.read", json!({})).await;
    let text = body.to_string();
    assert!(!text.contains("audit.jsonl"), "{text}");
    assert!(!text.to_lowercase().contains("directory"), "{text}");
}

#[tokio::test(flavor = "current_thread")]
async fn denied_call_stays_a_403_when_the_write_fails() {
    let f = fixture(true).await;
    f.break_log();
    // Non-object params are denied by the mediator.
    let (status, _) = f.call("data.read", json!("not-an-object")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(f.upstream_hits(), 0);
    let snap = f.state.metrics.snapshot();
    assert_eq!(snap.audit_write_failures, 1);
    assert_eq!(snap.audit_refused, 0, "a deny needs no extra refusal");
}

/// The default keeps the documented best-effort contract.
#[tokio::test(flavor = "current_thread")]
async fn default_still_forwards_when_the_write_fails() {
    let f = fixture(false).await;
    f.break_log();
    let (status, body) = f.call("data.read", json!({"path": "/tmp/x"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(f.upstream_hits(), 1);
    let snap = f.state.metrics.snapshot();
    assert_eq!(snap.audit_write_failures, 1);
    assert_eq!(snap.audit_refused, 0);
}

#[tokio::test(flavor = "current_thread")]
async fn health_reports_the_last_write_and_recovers_with_the_disk() {
    let f = fixture(true).await;
    let (status, body) = f.health().await;
    assert_eq!(
        (status, body["audit"].clone()),
        (StatusCode::OK, json!("ok"))
    );

    f.break_log();
    f.call("data.read", json!({})).await;
    let (status, body) = f.health().await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["status"], json!("audit_failing"));
    assert_eq!(body["audit"], json!("failing"));

    f.repair_log();
    let (status, _) = f.call("data.read", json!({})).await;
    assert_eq!(status, StatusCode::OK, "the next call is the probe");
    let (status, body) = f.health().await;
    assert_eq!(
        (status, body["audit"].clone()),
        (StatusCode::OK, json!("ok"))
    );
    assert_eq!(body["status"], json!("ok"));
}

/// Without the requirement a failing log is reported but never turns health red.
#[tokio::test(flavor = "current_thread")]
async fn health_stays_ok_for_a_failing_log_when_not_required() {
    let f = fixture(false).await;
    f.break_log();
    f.call("data.read", json!({})).await;
    let (status, body) = f.health().await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["audit"], json!("failing"));
}

#[test]
fn audit_required_without_a_log_is_a_config_error() {
    let config = ProxyConfig {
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
        audit_required: true,
        grant_key_file: None,
    };
    let error = match ProxyMediator::new(config) {
        Ok(_) => panic!("audit_required without audit_log must be rejected"),
        Err(error) => error.to_string(),
    };
    assert!(error.contains("audit_required needs audit_log"), "{error}");
}

#[test]
fn audit_required_defaults_to_off() {
    let config: ProxyConfig =
        serde_json::from_str(r#"{"bind":"a","upstream":"b","agent_id":"c"}"#).expect("config");
    assert!(!config.audit_required);
}
