//! HTTP transport for the guardian proxy — `axum` router with fail-closed forwarding.

#![forbid(unsafe_code)]

use std::sync::Arc;
use std::sync::atomic::Ordering;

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

use crate::audit_gate::{AUDIT_REFUSED_MESSAGE, record_audit, refuse_unaudited};
use crate::client_error::{
    GOVERNANCE_UNAVAILABLE, MEDIATOR_ERROR, UPSTREAM_READ_FAILED, UPSTREAM_UNREACHABLE, log_detail,
    transport_detail,
};
use crate::grants::CORRELATION_HEADER;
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
/// `caller` rules on the deprecated flat route and the MCP ingress. The value
/// is client-supplied and should be stripped/replaced by an authenticating
/// gateway in front of the proxy.
pub(crate) const CALLER_HEADER: &str = "x-do-harness-caller-id";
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
    if state.init_error.is_some() {
        // The cause was logged once at startup; /health is unauthenticated, so
        // it reports the state without the text.
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "degraded",
                "governance": governance,
                "error": GOVERNANCE_UNAVAILABLE,
            })),
        )
            .into_response();
    }
    // Last write wins, not a latch: the next successful append clears it.
    // Every allowed call still attempts a write, so traffic is the probe that
    // lets a recovered disk turn this green again.
    let audit = match (&state.audit, state.audit_last_ok.load(Ordering::Relaxed)) {
        (None, _) => "disabled",
        (Some(_), true) => "ok",
        (Some(_), false) => "failing",
    };
    // Enforcement is reported whether or not it is on: a deployment that
    // expects a grant requirement must be able to see it is actually loaded.
    let grants = if state.grants_enforced {
        "enforced"
    } else {
        "off"
    };
    let refusing = state.audit_required && audit == "failing";
    let (code, status) = if refusing {
        (StatusCode::SERVICE_UNAVAILABLE, "audit_failing")
    } else {
        (StatusCode::OK, "ok")
    };
    let body = serde_json::json!({
        "status": status,
        "governance": governance,
        "audit": audit,
        "grants": grants,
    });
    (code, Json(body)).into_response()
}

async fn metrics_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !state.metrics_authorized(&headers) {
        return unauthorized_response("missing or invalid metrics token");
    }
    Json(state.metrics.snapshot()).into_response()
}

async fn tool_call_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(call): Json<McpLikeToolCall>,
) -> Response {
    if state.init_error.is_some() {
        let body = serde_json::json!({"error": GOVERNANCE_UNAVAILABLE});
        return tag_response(
            (StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response(),
            None,
        );
    }
    let Some(mediator) = &state.mediator else {
        let body = serde_json::json!({"error": "mediator unavailable"});
        return tag_response(
            (StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response(),
            None,
        );
    };
    let call = call.with_caller(caller_from_headers(&headers));
    // The trusted context travels with the request, not the body: the grant is
    // read from the gateway's header and verified before the decision, so a
    // client cannot mint scope by putting anything in `params`.
    let scope = mediator.request_scope(&headers, &call);
    let correlation = scope.correlation_id();

    // Decision mapping is explicit and fail-closed: only an explicit Allow is
    // forwarded; denials and errors are returned as 403.
    let decision = match mediator.decide_with(&call, &scope) {
        Ok(d) => d,
        Err(e) => {
            let denied = crate::ForwardDecision::Deny {
                reason: format!("mediator error: {e}"),
            };
            state.metrics.inc_mediator_error();
            state.metrics.inc_deny();
            record_audit(&state, &call, &denied, Some(correlation)).await;
            log_detail(MEDIATOR_ERROR, &e);
            let body = serde_json::json!({"error": MEDIATOR_ERROR});
            return tag_response(
                (StatusCode::FORBIDDEN, Json(body)).into_response(),
                Some(correlation),
            );
        }
    };

    if !cfg!(feature = "agt-governance") {
        state.metrics.inc_stub_decision();
    }
    match &decision {
        crate::ForwardDecision::Allow => state.metrics.inc_allow(),
        crate::ForwardDecision::Deny { .. } => state.metrics.inc_deny(),
    }
    let outcome = record_audit(&state, &call, &decision, Some(correlation)).await;

    let response = match decision {
        crate::ForwardDecision::Deny { reason } => {
            let body = serde_json::json!({"error": reason});
            (StatusCode::FORBIDDEN, Json(body)).into_response()
        }
        crate::ForwardDecision::Allow if refuse_unaudited(&state, outcome) => {
            let body = serde_json::json!({"error": AUDIT_REFUSED_MESSAGE});
            (StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response()
        }
        crate::ForwardDecision::Allow => forward_to_upstream(&state, &call, &headers).await,
    };
    tag_response(response, Some(correlation))
}

/// Extracts the caller identity attribute from the [`CALLER_HEADER`] request
/// header, if present and non-empty. Shared by both mediation transports so a
/// policy `caller` rule sees the same identity attribute regardless of route.
pub(crate) fn caller_from_headers(headers: &HeaderMap) -> Option<String> {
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
fn tag_response(mut response: Response, correlation_id: Option<&str>) -> Response {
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
    // The client learns the opaque id its decision was recorded under, so a
    // report can be matched to a ledger line without either carrying the scope.
    if let Some(correlation_id) = correlation_id {
        if let Ok(value) = HeaderValue::from_str(correlation_id) {
            response.headers_mut().insert(CORRELATION_HEADER, value);
        }
    }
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
            log_detail(UPSTREAM_UNREACHABLE, transport_detail(e));
            let body = serde_json::json!({"error": UPSTREAM_UNREACHABLE});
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
            log_detail(UPSTREAM_READ_FAILED, transport_detail(e));
            let body = serde_json::json!({"error": UPSTREAM_READ_FAILED});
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
