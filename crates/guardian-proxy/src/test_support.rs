//! Shared fixtures for transport tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read as _, Write as _};
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse as _, Response};
use axum::routing::post;
use axum::{Json, Router};
use parking_lot::Mutex;
use serde_json::Value;

const CHUNK_BYTES: usize = 64 * 1024;
const REQUEST_PEEK_BYTES: usize = 4096;

/// Serves one chunked response that never ends and has no `Content-Length`.
///
/// Returns the upstream URL and a handle yielding how many body bytes were
/// written before the peer hung up, so a test can tell a capped read from one
/// that drains the stream.
pub(crate) fn spawn_endless_upstream() -> (String, std::thread::JoinHandle<usize>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; REQUEST_PEEK_BYTES];
        let _ = stream.read(&mut request);
        let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\n\r\n";
        if stream.write_all(head.as_bytes()).is_err() {
            return 0;
        }
        let chunk = vec![b'a'; CHUNK_BYTES];
        let size_line = format!("{CHUNK_BYTES:x}\r\n");
        let mut written = 0;
        while stream
            .write_all(size_line.as_bytes())
            .and_then(|()| stream.write_all(&chunk))
            .and_then(|()| stream.write_all(b"\r\n"))
            .is_ok()
        {
            written += CHUNK_BYTES;
        }
        written
    });
    (url, handle)
}

/// An upstream that merges a pull request only while its head is unchanged.
///
/// Every request is recorded, so a test can assert that a denied call never
/// reached it and that an accepted one reached it once. `head` is shared so a
/// test can move it after the approval and prove the stale write is refused.
pub(crate) struct MergeUpstream {
    /// Base URL to configure as the proxy's upstream.
    pub(crate) url: String,
    /// Every body the upstream received, in order.
    pub(crate) calls: Arc<Mutex<Vec<Value>>>,
    /// Head SHAs the upstream actually merged.
    pub(crate) merged: Arc<Mutex<Vec<String>>>,
    /// Current head SHA; a merge at any other revision is refused.
    pub(crate) head: Arc<Mutex<String>>,
}

impl MergeUpstream {
    /// Number of requests the upstream received.
    pub(crate) fn call_count(&self) -> usize {
        self.calls.lock().len()
    }

    /// Moves the head, as another push would.
    pub(crate) fn move_head(&self, head: &str) {
        *self.head.lock() = head.to_string();
    }
}

/// State the merge handler needs: recorded calls, merged revisions, head.
type MergeState = (
    Arc<Mutex<Vec<Value>>>,
    Arc<Mutex<Vec<String>>>,
    Arc<Mutex<String>>,
);

/// The revision a merge request for either transport carries.
fn merge_revision(body: &Value) -> String {
    body.pointer("/params/arguments/sha")
        .or_else(|| body.pointer("/params/sha"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Spawns the merge upstream holding `head`.
pub(crate) async fn spawn_merge_upstream(head: &str) -> MergeUpstream {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let merged = Arc::new(Mutex::new(Vec::new()));
    let head = Arc::new(Mutex::new(head.to_string()));
    let router = Router::new().route("/", post(merge_handler)).with_state((
        Arc::clone(&calls),
        Arc::clone(&merged),
        Arc::clone(&head),
    ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind merge upstream");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, router)
            .await
            .expect("merge upstream serve");
    });
    MergeUpstream {
        url: format!("http://{addr}"),
        calls,
        merged,
        head,
    }
}

/// Answers a merge only when the requested revision is still the head.
async fn merge_handler(
    State((calls, merged, head)): State<MergeState>,
    Json(body): Json<Value>,
) -> Response {
    calls.lock().push(body.clone());
    let revision = merge_revision(&body);
    let accepted = revision == *head.lock();
    if accepted {
        merged.lock().push(revision);
    }
    let status = if accepted {
        StatusCode::OK
    } else {
        StatusCode::CONFLICT
    };
    // A JSON-RPC request (the MCP surface) needs a JSON-RPC reply; the flat
    // route passes the body through, so it gets the payload itself.
    if body.get("method").and_then(Value::as_str).is_none() {
        let payload = if accepted {
            serde_json::json!({"merged": true})
        } else {
            serde_json::json!({"error": "head moved"})
        };
        return (status, Json(payload)).into_response();
    }
    let id = body.get("id").cloned().unwrap_or(Value::Null);
    let reply = if accepted {
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [{"type": "text", "text": "merged"}],
                "isError": false
            },
        })
    } else {
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32000, "message": "head moved"},
        })
    };
    (status, Json(reply)).into_response()
}
