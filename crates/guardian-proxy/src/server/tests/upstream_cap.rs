//! Upstream size cap for bodies that carry no `Content-Length`.

use std::time::{Duration, Instant};

use super::*;
use crate::test_support::spawn_endless_upstream;

/// An endless body would otherwise run into the 30s client timeout.
const PROMPT_ERROR_DEADLINE: Duration = Duration::from_secs(10);

#[tokio::test(flavor = "current_thread")]
async fn chunked_upstream_body_is_cut_off_at_the_cap() {
    let (url, upstream) = spawn_endless_upstream();
    let router = create_router(test_mediator_with_upstream(&url));
    let body = serde_json::to_string(&json!({"tool":"data.read","params":{}})).expect("json");
    let req = Request::builder()
        .uri("/mcp/tools/call")
        .method("POST")
        .header("content-type", "application/json")
        .body(AxumBody::from(body))
        .expect("request");

    let started = Instant::now();
    let resp = router.oneshot(req).await.expect("response");
    let elapsed = started.elapsed();

    assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
    assert!(elapsed < PROMPT_ERROR_DEADLINE, "took {elapsed:?}");
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("bytes");
    let val: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(val["error"], json!("upstream response exceeds size limit"));
    // Joining on the runtime thread would starve the task that closes the socket.
    tokio::task::spawn_blocking(move || upstream.join())
        .await
        .expect("join task")
        .expect("upstream thread");
}
