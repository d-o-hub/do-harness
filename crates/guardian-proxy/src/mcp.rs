//! MCP Streamable HTTP ingress for the guardian proxy (protocol 2026-07-28).

#![forbid(unsafe_code)]

use std::borrow::Cow;

use axum::Router;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, CustomRequest,
    CustomResult, ErrorCode, Implementation, ListToolsResult, PaginatedRequestParams,
    ProtocolVersion, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::{Value, json};

use crate::audit_gate::{AUDIT_REFUSED_MESSAGE, record_audit, refuse_unaudited};
use crate::client_error::{GOVERNANCE_UNAVAILABLE, INTERNAL_ERROR, MEDIATOR_ERROR, log_detail};
use crate::server::{MAX_REQUEST_BYTES, caller_from_headers};
use crate::state::AppState;
use crate::{ForwardDecision, McpLikeToolCall, RequestScope};

mod forward;

/// Generic internal error for the client; the cause goes to the server log.
fn internal(what: &str, detail: &dyn std::fmt::Display) -> McpError {
    log_detail(what, detail);
    McpError::internal_error(INTERNAL_ERROR, None)
}

/// Protocol revision served on the MCP endpoint.
pub(crate) const MCP_PROTOCOL_VERSION: &str = "2026-07-28";

/// Extracts the caller identity attribute (the `X-Do-Harness-Caller-Id`
/// request header, [`crate::server::CALLER_HEADER`]) from the per-request HTTP
/// parts the Streamable HTTP transport injects into the request context,
/// mirroring the flat route: policy `caller` rules see the same identity
/// attribute on both transports, and the header's trust still depends on an
/// authenticating gateway stripping client-supplied values. It never
/// establishes a principal and never satisfies a protected call's grant.
fn caller_from_context(context: &RequestContext<RoleServer>) -> Option<String> {
    request_parts(context).and_then(|parts| caller_from_headers(&parts.headers))
}

/// The per-request HTTP parts the Streamable HTTP transport injects.
fn request_parts(context: &RequestContext<RoleServer>) -> Option<&axum::http::request::Parts> {
    context.extensions.get::<axum::http::request::Parts>()
}

/// Resolves the trusted request scope from the same HTTP parts, through the
/// mediator both transports share.
///
/// A call whose HTTP parts are missing cannot carry a verified grant, so it is
/// scoped without one: a protected tool is then denied rather than trusted.
fn scope_for(
    state: &AppState,
    context: &RequestContext<RoleServer>,
    call: &McpLikeToolCall,
) -> RequestScope {
    match (&state.mediator, request_parts(context)) {
        (Some(mediator), Some(parts)) => mediator.request_scope(&parts.headers, call),
        _ => RequestScope::without_grant(call),
    }
}

/// Protocol revisions served on the MCP endpoint.
static SUPPORTED_VERSIONS: [ProtocolVersion; 1] = [ProtocolVersion::V_2026_07_28];

/// MCP server handler backed by the shared proxy state.
///
/// `tools/list` is forwarded to the upstream endpoint; any other custom
/// method is denied and audited without contacting it. `tools/call` is
/// mediated: only an explicit `Allow` is forwarded, denials
/// and infrastructure errors fail closed.
#[derive(Clone)]
pub struct McpIngress {
    state: AppState,
}

impl McpIngress {
    /// Creates a handler over the shared proxy state.
    #[must_use]
    pub fn new(state: AppState) -> Self {
        Self { state }
    }

    /// Shared proxy state (mediator, upstream client, audit, metrics).
    #[must_use]
    pub fn state(&self) -> &AppState {
        &self.state
    }

    /// Fails closed while governance is unavailable.
    fn ensure_ready(&self) -> Result<(), McpError> {
        if self.state.init_error.is_some() {
            return Err(McpError::internal_error(GOVERNANCE_UNAVAILABLE, None));
        }
        if self.state.mediator.is_none() {
            return Err(McpError::internal_error("mediator unavailable", None));
        }
        Ok(())
    }

    /// Runs the mediation pipeline for a tool call.
    ///
    /// Returns `Ok(Some(denial))` when the call is denied (audit and metrics
    /// already recorded), `Ok(None)` on allow, and `Err` for infrastructure
    /// failures; only `Ok(None)` may be forwarded.
    async fn mediate(
        &self,
        call: &McpLikeToolCall,
        scope: &RequestScope,
    ) -> Result<Option<CallToolResponse>, McpError> {
        let Some(mediator) = &self.state.mediator else {
            return Err(McpError::internal_error("mediator unavailable", None));
        };
        let correlation = scope.correlation_id();
        let decision = match mediator.decide_with(call, scope) {
            Ok(decision) => decision,
            Err(err) => {
                let denied = ForwardDecision::Deny {
                    reason: format!("mediator error: {err}"),
                };
                self.state.metrics.inc_mediator_error();
                self.state.metrics.inc_deny();
                record_audit(&self.state, call, &denied, Some(correlation)).await;
                log_detail(MEDIATOR_ERROR, &err);
                return Err(McpError::internal_error(MEDIATOR_ERROR, None));
            }
        };
        if !cfg!(feature = "agt-governance") {
            self.state.metrics.inc_stub_decision();
        }
        match &decision {
            ForwardDecision::Allow => self.state.metrics.inc_allow(),
            ForwardDecision::Deny { .. } => self.state.metrics.inc_deny(),
        }
        let outcome = record_audit(&self.state, call, &decision, Some(correlation)).await;
        match decision {
            ForwardDecision::Deny { reason } => {
                let text = ContentBlock::text(format!("denied by governance: {reason}"));
                Ok(Some(CallToolResult::error(vec![text]).into()))
            }
            ForwardDecision::Allow if refuse_unaudited(&self.state, outcome) => {
                Err(McpError::internal_error(AUDIT_REFUSED_MESSAGE, None))
            }
            ForwardDecision::Allow => Ok(None),
        }
    }
}

impl ServerHandler for McpIngress {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        info.server_info = Implementation::new("guardian-proxy", env!("CARGO_PKG_VERSION"));
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(&SUPPORTED_VERSIONS)
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        self.ensure_ready()?;
        let params = match request {
            Some(request) => serde_json::to_value(&request)
                .map_err(|err| internal("serialize tools/list", &err))?,
            None => json!({}),
        };
        let result = forward::request(&self.state, "tools/list", None, params, &context.id).await?;
        serde_json::from_value(result).map_err(|err| internal("invalid tools/list result", &err))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        self.ensure_ready()?;
        let call = McpLikeToolCall::new(
            request.name.to_string(),
            request.arguments.clone().map(Value::Object),
        )
        .with_caller(caller_from_context(&context));
        let scope = scope_for(&self.state, &context, &call);
        if let Some(denial) = self.mediate(&call, &scope).await? {
            return Ok(denial);
        }
        let params =
            serde_json::to_value(&request).map_err(|err| internal("serialize tools/call", &err))?;
        let result = forward::request(
            &self.state,
            "tools/call",
            Some(request.name.as_ref()),
            params,
            &context.id,
        )
        .await?;
        let result: CallToolResult = serde_json::from_value(result)
            .map_err(|err| internal("invalid tools/call result", &err))?;
        Ok(result.into())
    }

    async fn on_custom_request(
        &self,
        request: CustomRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<CustomResult, McpError> {
        self.ensure_ready()?;
        // Default-deny: no policy rule can describe what an unmediated method
        // does, so it is audited and refused without contacting the upstream.
        let reason = format!(
            "MCP method `{}` is not mediated; denied by default",
            request.method
        );
        let call = McpLikeToolCall::new(request.method, request.params)
            .with_caller(caller_from_context(&context));
        let scope = scope_for(&self.state, &context, &call);
        let denied = ForwardDecision::Deny {
            reason: reason.clone(),
        };
        self.state.metrics.inc_deny();
        record_audit(&self.state, &call, &denied, Some(scope.correlation_id())).await;
        Err(McpError::new(ErrorCode::METHOD_NOT_FOUND, reason, None))
    }
}

/// Builds the Streamable HTTP service: modern-only, stateless, JSON responses.
///
/// Per-request protocol metadata is required, sessions are disabled, and the
/// request body is capped at the same one-mebibyte bound as the legacy route.
#[must_use]
pub fn service(state: AppState) -> StreamableHttpService<McpIngress, LocalSessionManager> {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_stateless_protocol_metadata_required(true)
        .with_allowed_origins(state.allowed_origins.clone())
        .with_max_request_body_bytes(MAX_REQUEST_BYTES);
    let manager = LocalSessionManager::default().into();
    StreamableHttpService::new(move || Ok(McpIngress::new(state.clone())), manager, config)
}

/// Mounts the MCP endpoint at `/mcp` on `router`.
///
/// Generic over the router's state so the endpoint can be mounted before the
/// ingress-auth layer is applied (the nested transport itself needs no state).
pub fn mount<S>(router: Router<S>, state: AppState) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    router.nest_service("/mcp", service(state))
}

#[cfg(test)]
mod tests;
