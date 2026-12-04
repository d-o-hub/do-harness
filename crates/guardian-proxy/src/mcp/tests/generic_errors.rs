//! MCP errors carry fixed phrases, never upstream or internal detail.

use super::*;

const PRIVATE_PATH: &str = "/srv/private/path";

/// Starts an upstream that answers every request with `reply(id)`.
async fn scripted_upstream(reply: fn(Value) -> Value) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind upstream");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let router = Router::new().route(
        "/",
        post(move |Json(body): Json<Value>| async move {
            Json(reply(body.get("id").cloned().unwrap_or(json!(1))))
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

#[tokio::test(flavor = "current_thread")]
async fn upstream_error_keeps_the_code_but_not_the_message_or_data() {
    let url = scripted_upstream(|id| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32602,
                "message": "stack trace at /srv/private/path/app.py:42",
                "data": {"trace": "secret-frame"}
            }
        })
    })
    .await;
    let router = create_router(test_mediator(&url));
    let response = router.oneshot(list_request()).await.expect("response");
    let value = body_json(response).await;
    assert_eq!(value["error"]["code"], json!(-32602), "{value}");
    assert_eq!(message_of(&value), "upstream error", "{value}");
    let text = value.to_string();
    for leaked in [PRIVATE_PATH, "secret-frame", "stack trace"] {
        assert!(!text.contains(leaked), "{leaked:?} leaked: {text}");
    }
    assert!(value["error"].get("data").is_none(), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn unreachable_upstream_reports_only_a_fixed_phrase() {
    let upstream = format!("http://user:s3cret-pw@127.0.0.1:1{PRIVATE_PATH}");
    let router = create_router(test_mediator(&upstream));
    let response = router.oneshot(list_request()).await.expect("response");
    let value = body_json(response).await;
    assert_eq!(message_of(&value), "upstream unreachable", "{value}");
    let text = value.to_string();
    for leaked in ["s3cret-pw", PRIVATE_PATH, "127.0.0.1", "refused"] {
        assert!(!text.contains(leaked), "{leaked:?} leaked: {text}");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn malformed_upstream_result_is_a_generic_internal_error() {
    let url = scripted_upstream(
        |id| json!({"jsonrpc": "2.0", "id": id, "result": {"tools": "not-a-list"}}),
    )
    .await;
    let router = create_router(test_mediator(&url));
    let response = router.oneshot(list_request()).await.expect("response");
    let value = body_json(response).await;
    assert_eq!(message_of(&value), "internal error", "{value}");
    assert!(!value.to_string().contains("not-a-list"), "{value}");
}

#[tokio::test(flavor = "current_thread")]
async fn degraded_state_does_not_echo_the_startup_error() {
    let router = create_router_degraded(format!("cannot read policy {PRIVATE_PATH}/policy.yaml"));
    let response = router.oneshot(list_request()).await.expect("response");
    let value = body_json(response).await;
    assert_eq!(message_of(&value), "governance unavailable", "{value}");
    assert!(!value.to_string().contains(PRIVATE_PATH), "{value}");
}
