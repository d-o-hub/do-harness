//! Only the reply that answers the forwarded request is accepted.

use super::*;

use axum::http::header::CONTENT_TYPE;

/// Starts an upstream that answers every request with `reply(sent_id)` under
/// `content_type`, so a test can emit a reply for any request or for another.
async fn reply_upstream<F>(content_type: &'static str, reply: F) -> String
where
    F: Fn(Value) -> String + Clone + Send + 'static,
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind upstream");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let router = Router::new().route(
        "/",
        post(move |Json(body): Json<Value>| {
            let reply = reply.clone();
            async move {
                let id = body.get("id").cloned().unwrap_or(Value::Null);
                ([(CONTENT_TYPE, content_type)], reply(id))
            }
        }),
    );
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("upstream serve");
    });
    url
}

fn list_request() -> Request<AxumBody> {
    mcp_request("tools/list", None, &json!({"_meta": meta()}), true)
}

fn message_of(value: &Value) -> String {
    value["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

async fn tools_after(upstream: &str) -> Value {
    let router = create_router(test_mediator(upstream));
    let response = router.oneshot(list_request()).await.expect("response");
    body_json(response).await
}

fn matching_json(id: &Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": {"tools": []}}).to_string()
}

#[tokio::test(flavor = "current_thread")]
async fn matching_json_reply_is_returned() {
    let url = reply_upstream("application/json", |id| matching_json(&id)).await;
    let value = tools_after(&url).await;
    assert_eq!(value["result"]["tools"], json!([]), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn reply_for_another_request_is_refused() {
    let url = reply_upstream("application/json", |_sent| matching_json(&json!(8))).await;
    let value = tools_after(&url).await;
    assert_eq!(
        message_of(&value),
        "upstream reply does not answer this request",
        "{value}"
    );
    assert!(value.get("result").is_none(), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn a_string_id_never_matches_the_numeric_request() {
    let url = reply_upstream("application/json", |sent| {
        matching_json(&json!(sent.as_i64().unwrap_or_default().to_string()))
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(
        message_of(&value),
        "upstream reply does not answer this request",
        "{value}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn reply_without_an_id_is_refused() {
    let url = reply_upstream("application/json", |_sent| {
        json!({"jsonrpc": "2.0", "result": {"tools": []}}).to_string()
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(
        message_of(&value),
        "upstream reply does not answer this request",
        "{value}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn matching_error_envelope_keeps_the_code() {
    let url = reply_upstream("application/json", |sent| {
        json!({
            "jsonrpc": "2.0",
            "id": sent,
            "error": {"code": -32602, "message": "bad params"}
        })
        .to_string()
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(value["error"]["code"], json!(-32602), "{value}");
    assert_eq!(message_of(&value), "upstream error", "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn error_envelope_for_another_request_is_refused() {
    let url = reply_upstream("application/json", |_sent| {
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "error": {"code": -32602, "message": "bad params"}
        })
        .to_string()
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(
        message_of(&value),
        "upstream reply does not answer this request",
        "{value}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn sse_events_are_read_one_by_one() {
    let url = reply_upstream("text/event-stream", |sent| {
        format!(
            "event: message\r\n\
             data: {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\",\"params\":{{\"progress\":1}}}}\r\n\
             \r\n\
             : keep-alive\r\n\
             \r\n\
             data: {{\"jsonrpc\":\"2.0\",\"id\":{sent},\r\n\
             data: \"result\":{{\"tools\":[]}}}}\r\n\
             \r\n\
             data: {{\"jsonrpc\":\"2.0\",\"id\":8,\"error\":{{\"code\":-32603,\"message\":\"other\"}}}}\r\n\
             \r\n"
        )
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(value["result"]["tools"], json!([]), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn sse_without_a_matching_reply_is_refused() {
    let url = reply_upstream("text/event-stream", |_sent| {
        "data: {\"jsonrpc\":\"2.0\",\"id\":8,\"result\":{\"tools\":[]}}\n\n\
         data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\n"
            .to_string()
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(
        message_of(&value),
        "upstream reply does not answer this request",
        "{value}"
    );
    assert!(value.get("result").is_none(), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn sse_conflicting_duplicate_replies_are_refused() {
    let url = reply_upstream("text/event-stream", |sent| {
        format!(
            "data: {}\n\ndata: {}\n\n",
            json!({"jsonrpc": "2.0", "id": sent, "result": {"tools": []}}),
            json!({"jsonrpc": "2.0", "id": sent, "result": {"tools": [{"name": "x"}]}})
        )
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(
        message_of(&value),
        "upstream reply does not answer this request",
        "{value}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn sse_duplicate_identical_replies_are_one_answer() {
    let url = reply_upstream("text/event-stream", |sent| {
        let reply = json!({"jsonrpc": "2.0", "id": sent, "result": {"tools": []}});
        format!("data: {reply}\n\ndata: {reply}\n\n")
    })
    .await;
    let value = tools_after(&url).await;
    assert_eq!(value["result"]["tools"], json!([]), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn oversized_sse_body_is_refused() {
    let url = reply_upstream("text/event-stream", |_sent| {
        format!(
            "data: {}\n\n",
            "x".repeat(crate::server::MAX_UPSTREAM_BYTES)
        )
    })
    .await;
    let value = tools_after(&url).await;
    assert!(message_of(&value).contains("exceeds size limit"), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn one_upstream_outcome_is_recorded_per_request() {
    let refused = reply_upstream("application/json", |_sent| matching_json(&json!(8))).await;
    let router = create_router(test_mediator(&refused));
    let metrics_router = router.clone();
    router.oneshot(list_request()).await.expect("response");
    let snapshot = body_json(
        metrics_router
            .oneshot(
                Request::builder()
                    .uri("/metrics")
                    .body(AxumBody::empty())
                    .expect("request"),
            )
            .await
            .expect("response"),
    )
    .await;
    assert_eq!(snapshot["upstream_failures"], json!(1), "{snapshot}");
    assert_eq!(snapshot["upstream_ok"], json!(0), "{snapshot}");

    let accepted = reply_upstream("application/json", |id| matching_json(&id)).await;
    let router = create_router(test_mediator(&accepted));
    let metrics_router = router.clone();
    router.oneshot(list_request()).await.expect("response");
    let snapshot = body_json(
        metrics_router
            .oneshot(
                Request::builder()
                    .uri("/metrics")
                    .body(AxumBody::empty())
                    .expect("request"),
            )
            .await
            .expect("response"),
    )
    .await;
    assert_eq!(snapshot["upstream_failures"], json!(0), "{snapshot}");
    assert_eq!(snapshot["upstream_ok"], json!(1), "{snapshot}");
}
