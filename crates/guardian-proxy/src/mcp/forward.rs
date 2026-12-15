//! Raw JSON-RPC forwarding to the upstream MCP endpoint.

#![forbid(unsafe_code)]

use rmcp::ErrorData as McpError;
use rmcp::model::{ErrorCode, RequestId};
use serde_json::{Value, json};

use crate::client_error::{
    UPSTREAM_ERROR, UPSTREAM_READ_FAILED, UPSTREAM_REPLY_MISMATCH, UPSTREAM_UNREACHABLE,
    log_detail, transport_detail,
};
use crate::server::{CappedReadError, MAX_UPSTREAM_BYTES, read_capped};
use crate::state::AppState;

/// Why an upstream body carried no usable reply.
enum ReplyError {
    /// The body is not a JSON document at all.
    Unreadable,
    /// The body parsed, but no reply answers the request that was sent.
    Unanswered(String),
}

/// Forwards a single JSON-RPC request and returns its `result` value.
///
/// Fail-closed: transport errors, oversized bodies, non-JSON payloads, a reply
/// that does not answer this request, and upstream JSON-RPC errors all surface
/// as [`McpError`]; the caller never receives a partial result. Both response
/// formats share one validation path: only a reply carrying this request's own
/// `id` — compared by type and value, so numeric `7` never accepts `"7"` — is
/// accepted. SSE bodies are read event by event, so a progress notification or
/// another request's reply can never stand in for the answer; full streaming is
/// out of scope.
pub(super) async fn request(
    state: &AppState,
    method: &str,
    name: Option<&str>,
    params: Value,
    id: &RequestId,
) -> Result<Value, McpError> {
    let id = serde_json::to_value(id).unwrap_or(Value::Null);
    let body = json!({
        "jsonrpc": "2.0",
        "id": &id,
        "method": method,
        "params": params,
    });

    let mut req = state
        .client
        .post(&state.upstream)
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", super::MCP_PROTOCOL_VERSION)
        .header("mcp-method", method);
    if let Some(name) = name {
        let value = axum::http::HeaderValue::from_str(name).map_err(|_| {
            McpError::invalid_params("tool name is not header-safe for Mcp-Name", None)
        })?;
        req = req.header("mcp-name", value);
    }

    let response = req.json(&body).send().await.map_err(|err| {
        state.metrics.inc_upstream_failure();
        log_detail(UPSTREAM_UNREACHABLE, transport_detail(err));
        McpError::internal_error(UPSTREAM_UNREACHABLE, None)
    })?;

    let is_sse = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/event-stream"));
    if response
        .content_length()
        .is_some_and(|len| len > MAX_UPSTREAM_BYTES as u64)
    {
        state.metrics.inc_upstream_failure();
        return Err(McpError::internal_error(
            "upstream response exceeds size limit",
            None,
        ));
    }
    let bytes = read_capped(response, MAX_UPSTREAM_BYTES)
        .await
        .map_err(|err| {
            state.metrics.inc_upstream_failure();
            match err {
                CappedReadError::TooLarge => {
                    McpError::internal_error("upstream response exceeds size limit", None)
                }
                CappedReadError::Transport(err) => {
                    log_detail(UPSTREAM_READ_FAILED, transport_detail(err));
                    McpError::internal_error(UPSTREAM_READ_FAILED, None)
                }
            }
        })?;

    let reply = if is_sse {
        reply_for(sse_messages(&bytes), &id)
    } else {
        json_message(&bytes).map_or(Err(ReplyError::Unreadable), |message| {
            reply_for(vec![message], &id)
        })
    };
    let envelope = match reply {
        Ok(envelope) => envelope,
        Err(error) => return Err(reply_error(state, error)),
    };

    if let Some(error) = envelope.get("error") {
        state.metrics.inc_upstream_failure();
        let code = error
            .get("code")
            .and_then(Value::as_i64)
            .and_then(|code| i32::try_from(code).ok())
            .unwrap_or(ErrorCode::INTERNAL_ERROR.0);
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("upstream error");
        // The upstream's own message and data may expose its internals, so only
        // the code (which keeps the protocol meaning) reaches the client.
        log_detail(UPSTREAM_ERROR, format!("code {code}: {message}"));
        return Err(McpError::new(ErrorCode(code), UPSTREAM_ERROR, None));
    }

    let Some(result) = envelope.get("result") else {
        state.metrics.inc_upstream_failure();
        return Err(McpError::internal_error(
            "upstream response missing result",
            None,
        ));
    };
    state.metrics.inc_upstream_ok();
    Ok(result.clone())
}

/// The client-facing error for a body that carried no usable reply.
///
/// The concrete reason (which id was expected, what arrived) stays in the
/// operator log; the client only learns that the upstream did not answer.
fn reply_error(state: &AppState, error: ReplyError) -> McpError {
    state.metrics.inc_upstream_failure();
    match error {
        ReplyError::Unreadable => {
            McpError::internal_error("upstream response is not a JSON-RPC message", None)
        }
        ReplyError::Unanswered(detail) => {
            log_detail(UPSTREAM_REPLY_MISMATCH, detail);
            McpError::internal_error(UPSTREAM_REPLY_MISMATCH, None)
        }
    }
}

/// The single JSON value a non-SSE body carries, if it is JSON at all.
fn json_message(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice(bytes).ok()
}

/// Parses an SSE body into the JSON values its events carry.
///
/// One JSON-RPC message may be split across several `data:` lines of a single
/// event, and an event ends at a blank line, so its data lines are joined with
/// newlines before parsing. Comments, other SSE fields, and events whose data
/// is not JSON are skipped.
fn sse_messages(bytes: &[u8]) -> Vec<Value> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Vec::new();
    };
    let mut messages = Vec::new();
    let mut data: Vec<&str> = Vec::new();
    for line in text
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .chain(std::iter::once(""))
    {
        if line.is_empty() {
            if !data.is_empty() {
                if let Ok(value) = serde_json::from_str::<Value>(&data.join("\n")) {
                    messages.push(value);
                }
                data.clear();
            }
            continue;
        }
        if line.starts_with(':') {
            continue;
        }
        let Some(rest) = line.strip_prefix("data:") else {
            continue;
        };
        data.push(rest.strip_prefix(' ').unwrap_or(rest));
    }
    messages
}

/// Selects the reply that answers `expected`.
///
/// Only a message whose `id` equals the request's own id — by type and value,
/// so numeric `7` and string `"7"` are different requests — counts as a reply;
/// requests and notifications (any message carrying a `method`) and replies to
/// other requests are skipped. Two matching replies that disagree leave no
/// single answer to return, so they fail closed rather than picking one.
fn reply_for(messages: Vec<Value>, expected: &Value) -> Result<Value, ReplyError> {
    let mut matched: Option<Value> = None;
    for message in messages {
        if message.get("method").is_some() || message.get("id") != Some(expected) {
            continue;
        }
        match &matched {
            None => matched = Some(message),
            Some(earlier) if *earlier == message => {}
            Some(_) => {
                return Err(ReplyError::Unanswered(format!(
                    "upstream sent conflicting replies for id {expected}"
                )));
            }
        }
    }
    matched.ok_or_else(|| ReplyError::Unanswered(format!("no reply for id {expected}")))
}
