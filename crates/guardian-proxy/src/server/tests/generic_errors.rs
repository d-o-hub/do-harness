//! Client responses carry fixed phrases, never upstream or internal detail.

use std::io::{Read as _, Write as _};

use super::*;

/// Distinctive text that must never reach a client.
const SECRET: &str = "s3cret-pw";
const PRIVATE_PATH: &str = "/srv/private/path";

fn call_request() -> Request<AxumBody> {
    let body = serde_json::to_string(&json!({"tool": "data.read", "params": {}})).expect("json");
    Request::builder()
        .uri("/mcp/tools/call")
        .method("POST")
        .header("content-type", "application/json")
        .body(AxumBody::from(body))
        .expect("request")
}

async fn body_of(resp: Response) -> (StatusCode, String) {
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("bytes");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test(flavor = "current_thread")]
async fn unreachable_upstream_reports_only_a_fixed_phrase() {
    // The configured URL carries credentials and a path; port 1 refuses.
    let upstream = format!("http://user:{SECRET}@127.0.0.1:1{PRIVATE_PATH}");
    let router = create_router(test_mediator_with_upstream(&upstream));
    let (status, body) = body_of(router.oneshot(call_request()).await.expect("response")).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    let value: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(value["error"], json!("upstream unreachable"), "{body}");
    for leaked in [SECRET, PRIVATE_PATH, "127.0.0.1", "refused", "connect"] {
        assert!(!body.contains(leaked), "{leaked:?} leaked: {body}");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn truncated_upstream_body_reports_only_a_fixed_phrase() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; 4096];
        let _ = stream.read(&mut request);
        // Promises 100 bytes, sends 5, then hangs up.
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\nshort");
    });
    let router = create_router(test_mediator_with_upstream(&url));
    let (status, body) = body_of(router.oneshot(call_request()).await.expect("response")).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    let value: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(value["error"], json!("upstream read failed"), "{body}");
    assert!(!body.contains("127.0.0.1"), "{body}");
    server.join().expect("server thread");
}

#[tokio::test(flavor = "current_thread")]
async fn degraded_state_does_not_echo_the_startup_error() {
    let cause = format!("cannot read policy {PRIVATE_PATH}/policy.yaml");
    let router = create_router_degraded(cause);

    let (status, body) = body_of(
        router
            .clone()
            .oneshot(call_request())
            .await
            .expect("response"),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let value: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(value["error"], json!("governance unavailable"), "{body}");
    assert!(!body.contains(PRIVATE_PATH), "{body}");

    let health = Request::builder()
        .uri("/health")
        .body(AxumBody::empty())
        .expect("request");
    let (status, body) = body_of(router.oneshot(health).await.expect("response")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let value: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(value["status"], json!("degraded"));
    assert_eq!(value["error"], json!("governance unavailable"), "{body}");
    assert!(!body.contains(PRIVATE_PATH), "{body}");
}

/// Policy-authored deny reasons are meant for the caller and stay as written.
#[tokio::test(flavor = "current_thread")]
async fn deny_reasons_are_still_returned() {
    let router = create_router(test_mediator_with_upstream("http://127.0.0.1:9"));
    let body = serde_json::to_string(&json!({"tool": "data.read", "params": "not-an-object"}))
        .expect("json");
    let req = Request::builder()
        .uri("/mcp/tools/call")
        .method("POST")
        .header("content-type", "application/json")
        .body(AxumBody::from(body))
        .expect("request");
    let (status, body) = body_of(router.oneshot(req).await.expect("response")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let value: Value = serde_json::from_str(&body).expect("json");
    let reason = value["error"].as_str().unwrap_or_default();
    assert!(!reason.is_empty() && reason != "mediator error", "{body}");
    // The exact wording belongs to the stub mediator; AGT words its own.
    #[cfg(not(feature = "agt-governance"))]
    assert!(reason.contains("invalid params: expected object"), "{body}");
}
