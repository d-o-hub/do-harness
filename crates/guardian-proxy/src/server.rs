//! HTTP transport for the guardian proxy — `axum` router with fail-closed forwarding.

#![forbid(unsafe_code)]

use std::sync::Arc;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::WWW_AUTHENTICATE},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::Value;

use crate::{AuditLog, McpLikeToolCall, ProxyMediator, state::AppState};

/// Maximum accepted request body (JSON tool call): one mebibyte.
pub(crate) const MAX_REQUEST_BYTES: usize = 1024 * 1024;
/// Maximum buffered upstream response body: one mebibyte.
pub(crate) const MAX_UPSTREAM_BYTES: usize = 1024 * 1024;

/// Why an upstream body could not be read under the size cap.
pub(crate) enum CappedReadError {
    /// The body grew past the cap; reading stopped there.
    TooLarge,
    /// The transport failed mid-body.
    Transport(reqwest::Error),
}

/// Reads `response` chunk by chunk, aborting as soon as the running total
/// passes `max`, so a chunked body with no `Content-Length` never sits whole
/// in memory.
pub(crate) async fn read_capped(
    mut response: reqwest::Response,
    max: usize,
) -> Result<Vec<u8>, CappedReadError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(CappedReadError::Transport)? {
        if body.len().saturating_add(chunk.len()) > max {
            return Err(CappedReadError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Response header advertising whether governance is enforced or stubbed.
const GOVERNANCE_HEADER: &str = "x-do-harness-governance";
/// Request header carrying the caller identity attribute used by policy
/// `caller` rules on the deprecated flat route. The value is client-supplied
/// and should be stripped/replaced by an authenticating gateway in front of
/// the proxy.
const CALLER_HEADER: &str = "x-do-harness-caller-id";
/// Response header marking the flat REST route as deprecated.
const DEPRECATION_HEADER: &str = "deprecation";
/// Successor link header name, advertised while `mcp-surface` is enabled.
#[cfg(feature = "mcp-surface")]
const SUCCESSOR_LINK_HEADER: &str = "link";
/// Successor route for the deprecated flat tool-call endpoint.
#[cfg(feature = "mcp-surface")]
const SUCCESSOR_LINK: &str = "</mcp>; rel=\"successor-version\"";

/// Creates the `axum` router for the proxy.
///
/// Routes:
/// - `GET /health` — 200 only while the mediator is initialized; 503 degraded.
/// - `GET /metrics` — observability counters (bearer token when configured).
/// - `POST /mcp/tools/call` — tool-call mediation (fail-closed, forwards on Allow),
///   behind the optional `ingress_token` bearer check.
/// - `POST /mcp` — the MCP ingress, carrying the same `ingress_token`
///   requirement when the `mcp-surface` feature is enabled.
///
/// Request bodies are capped at one mebibyte; upstream responses are buffered up to
/// the same bound. There is intentionally no `POST /` alias: one mediation
/// entry point keeps the attack surface minimal.
pub fn create_router(mediator: Arc<ProxyMediator>) -> Router {
    create_router_with_state(AppState::new(mediator))
}

/// Creates router with audit logging.
pub fn create_router_with_audit(mediator: Arc<ProxyMediator>, audit: AuditLog) -> Router {
    create_router_with_state(AppState::with_audit(mediator, audit))
}

/// Creates a degraded router: `/health` is 503 and every tool call is denied.
pub fn create_router_degraded(error: String) -> Router {
    create_router_with_state(AppState::degraded(error))
}

/// Creates a router from explicit state (shares the state's metrics handle).
///
/// With the `mcp-surface` feature, the MCP Streamable HTTP endpoint is mounted
/// at `/mcp` (modern protocol revision only); the legacy flat routes keep
/// precedence for their exact paths.
pub fn create_router_with_state(state: AppState) -> Router {
    create_router_with_transport(state, true)
}

/// Creates a router and chooses whether the deprecated flat transport is
/// mounted.
///
/// `transport_v1 = false` is the removal configuration: `/mcp/tools/call`
/// returns 404 while `/mcp` (with `mcp-surface`) and the observability routes
/// stay mounted. The default path keeps it enabled until
/// [`crate::TRANSPORT_V1_REMOVAL_TARGET`], and a test proves the disabled
/// router really does not serve the route.
pub fn create_router_with_transport(state: AppState, transport_v1: bool) -> Router {
    // Observability surface: `/health` stays probeable by orchestrators and
    // `/metrics` keeps its own `metrics_token`, so neither sits behind the
    // ingress token.
    let public = Router::new()
        .route("/health", get(health_handler))
        .route("/metrics", get(metrics_handler));

    // Mediation surface: the deprecated flat route plus, with `mcp-surface`,
    // the nested MCP transport. Both sit behind the ingress token so an
    // unauthenticated request never reaches mediation, audit, or `rmcp`.
    let mediation = if transport_v1 {
        Router::new().route("/mcp/tools/call", post(tool_call_handler))
    } else {
        Router::new()
    };
    #[cfg(feature = "mcp-surface")]
    let mediation = crate::mcp::mount(mediation, state.clone());
    // Applied last so it runs first; `DefaultBodyLimit` only sets a request
    // extension, so its position relative to the auth layer is immaterial.
    let mediation = mediation
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_ingress_auth,
        ));

    public.merge(mediation).with_state(state)
}

/// Bearer-credential gate for the mediation ingress.
///
/// Runs after routing and before the handler or the nested MCP transport, so an
/// unauthenticated request is rejected before mediation, audit, or upstream
/// contact. Unauthorized requests are not counted as decisions: no allow/deny
/// metric moves and no audit record is written.
async fn require_ingress_auth(
    State(state): State<AppState>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Response {
    if state.ingress_authorized(&headers) {
        return next.run(request).await;
    }
    unauthorized_response("missing or invalid ingress token")
}

/// Builds the RFC 9110 bearer challenge shared by both token checks.
fn unauthorized_response(message: &str) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(
            WWW_AUTHENTICATE,
            HeaderValue::from_static("Bearer realm=\"guardian-proxy\""),
        )],
        Json(serde_json::json!({ "error": message })),
    )
        .into_response()
}

async fn health_handler(State(state): State<AppState>) -> Response {
    // The compiled governance mode is reported on both paths: a stub build
    // permits well-formed calls, so a probe must be able to see that.
    let governance = crate::governance_mode().as_str();
    match &state.init_error {
        Some(error) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "degraded",
                "governance": governance,
                "error": error,
            })),
        )
            .into_response(),
        None => Json(serde_json::json!({
            "status": "ok",
            "governance": governance,
        }))
        .into_response(),
    }
}

async fn metrics_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !state.metrics_authorized(&headers) {
        return unauthorized_response("missing or invalid metrics token");
    }
    Json(state.metrics.snapshot()).into_response()
}

/// Whether a decision reached the audit log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuditOutcome {
    /// The record was appended.
    Recorded,
    /// No log is configured, or the append failed.
    Unrecorded,
}

/// True when an allowed call must be refused: `audit_required` is set and its
/// decision was not recorded. Counts the refusal. A denied call never needs
/// this, because it is already refused.
pub(crate) fn refuse_unaudited(state: &AppState, outcome: AuditOutcome) -> bool {
    let refuse = state.audit_required && outcome == AuditOutcome::Unrecorded;
    if refuse {
        state.metrics.inc_audit_refused();
    }
    refuse
}

/// Generic client message for a call refused over a failed audit write; the
/// cause is logged server-side by [`record_audit`].
pub(crate) const AUDIT_REFUSED_MESSAGE: &str = "audit unavailable; call refused";

pub(crate) async fn record_audit(
    state: &AppState,
    call: &McpLikeToolCall,
    decision: &crate::ForwardDecision,
) -> AuditOutcome {
    let Some(audit) = state.audit.clone() else {
        return AuditOutcome::Unrecorded;
    };
    // The audit log uses synchronous std::fs; append it on a blocking thread
    // so the current-thread executor is never stalled by disk I/O.
    let call = call.clone();
    let decision = decision.clone();
    let policy_sha256 = state
        .mediator
        .as_ref()
        .and_then(|mediator| mediator.policy_sha256())
        .map(str::to_owned);
    let written = tokio::task::spawn_blocking(move || {
        let mut guard = audit.blocking_lock();
        guard.append(&call, &decision, policy_sha256.as_deref())
    })
    .await;
    let outcome = match written {
        Ok(Ok(_record)) => AuditOutcome::Recorded,
        Ok(Err(err)) => {
            state.metrics.inc_audit_write_failure();
            eprintln!("guardian-proxy: ALERT: audit append failed: {err}");
            AuditOutcome::Unrecorded
        }
        Err(join_err) => {
            state.metrics.inc_audit_write_failure();
            eprintln!("guardian-proxy: ALERT: audit task failed: {join_err}");
            AuditOutcome::Unrecorded
        }
    };
    state
        .audit_last_ok
        .store(outcome == AuditOutcome::Recorded, std::sync::atomic::Ordering::Relaxed);
    outcome
}

async fn tool_call_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(call): Json<McpLikeToolCall>,
) -> Response {
    if let Some(error) = &state.init_error {
        let body = serde_json::json!({"error": format!("governance unavailable: {error}")});
        return tag_response((StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response());
    }
    let Some(mediator) = &state.mediator else {
        let body = serde_json::json!({"error": "mediator unavailable"});
        return tag_response((StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response());
    };
    let call = call.with_caller(caller_from_headers(&headers));

    // Decision mapping is explicit and fail-closed: only an explicit Allow is
    // forwarded; denials and errors are returned as 403.
    let decision = match mediator.decide(&call) {
        Ok(d) => d,
        Err(e) => {
            let denied = crate::ForwardDecision::Deny {
                reason: format!("mediator error: {e}"),
            };
            state.metrics.inc_mediator_error();
            state.metrics.inc_deny();
            record_audit(&state, &call, &denied).await;
            let body = serde_json::json!({"error": format!("mediator error: {e}")});
            return tag_response((StatusCode::FORBIDDEN, Json(body)).into_response());
        }
    };

    if !cfg!(feature = "agt-governance") {
        state.metrics.inc_stub_decision();
    }
    match &decision {
        crate::ForwardDecision::Allow => state.metrics.inc_allow(),
        crate::ForwardDecision::Deny { .. } => state.metrics.inc_deny(),
    }
    record_audit(&state, &call, &decision).await;

    let response = match decision {
        crate::ForwardDecision::Deny { reason } => {
            let body = serde_json::json!({"error": reason});
            (StatusCode::FORBIDDEN, Json(body)).into_response()
        }
        crate::ForwardDecision::Allow => forward_to_upstream(&state, &call, &headers).await,
    };
    tag_response(response)
}

/// Extracts the caller identity attribute from the `X-Do-Harness-Caller-Id`
/// request header, if present and non-empty.
fn caller_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get(CALLER_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Tags a legacy tool-call response with governance mode and deprecation.
///
/// The structured warning is emitted per request on purpose: this route is the
/// one an un-migrated client keeps calling, and an operator needs the removal
/// target in the proxy's own log, not only in a response header the client may
/// discard.
fn tag_response(mut response: Response) -> Response {
    eprintln!(
        "{}",
        serde_json::json!({
            "event": "transport_v1_deprecated",
            "route": "/mcp/tools/call",
            "successor": "/mcp",
            "removal_target": crate::TRANSPORT_V1_REMOVAL_TARGET,
        })
    );
    let mode = crate::governance_mode().as_str();
    response
        .headers_mut()
        .insert(GOVERNANCE_HEADER, HeaderValue::from_static(mode));
    response
        .headers_mut()
        .insert(DEPRECATION_HEADER, HeaderValue::from_static("true"));
    #[cfg(feature = "mcp-surface")]
    response.headers_mut().insert(
        SUCCESSOR_LINK_HEADER,
        HeaderValue::from_static(SUCCESSOR_LINK),
    );
    response
}

async fn forward_to_upstream(
    state: &AppState,
    call: &McpLikeToolCall,
    headers: &HeaderMap,
) -> Response {
    let url = state.upstream.clone();
    // Forward JSON body to upstream via POST.
    let mut req = state.client.post(&url).json(call);

    // Propagate content-type if caller set it; reqwest already sets json header, so keep minimal.
    if let Some(ct) = headers.get("content-type").and_then(|v| v.to_str().ok()) {
        req = req.header("content-type", ct);
    }

    let upstream_resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            state.metrics.inc_upstream_failure();
            let body = serde_json::json!({"error": format!("upstream unreachable: {e}")});
            return (StatusCode::BAD_GATEWAY, Json(body)).into_response();
        }
    };

    let status =
        StatusCode::from_u16(upstream_resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    // Buffer the upstream body under an explicit cap instead of trusting it.
    if upstream_resp
        .content_length()
        .is_some_and(|len| len > MAX_UPSTREAM_BYTES as u64)
    {
        state.metrics.inc_upstream_failure();
        let body = serde_json::json!({"error": "upstream response exceeds size limit"});
        return (StatusCode::BAD_GATEWAY, Json(body)).into_response();
    }
    let bytes = match read_capped(upstream_resp, MAX_UPSTREAM_BYTES).await {
        Ok(bytes) => bytes,
        Err(CappedReadError::TooLarge) => {
            state.metrics.inc_upstream_failure();
            let body = serde_json::json!({"error": "upstream response exceeds size limit"});
            return (StatusCode::BAD_GATEWAY, Json(body)).into_response();
        }
        Err(CappedReadError::Transport(e)) => {
            state.metrics.inc_upstream_failure();
            let body = serde_json::json!({"error": format!("upstream read failed: {e}")});
            return (StatusCode::BAD_GATEWAY, Json(body)).into_response();
        }
    };
    state.metrics.inc_upstream_ok();

    // Try to return JSON if upstream returned JSON, otherwise raw bytes.
    if let Ok(json_val) = serde_json::from_slice::<Value>(&bytes) {
        let mut resp = Json(json_val).into_response();
        *resp.status_mut() = status;
        resp
    } else {
        let mut resp = Response::new(Body::from(bytes));
        *resp.status_mut() = status;
        resp
    }
}

#[cfg(test)]
mod tests;
