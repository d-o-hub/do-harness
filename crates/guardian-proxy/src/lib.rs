//! Optional guardian proxy library — adjacent to the dev harness.
//!
//! Always compiled; when `agt-governance` is off, decisions are permissive
//! (stub). When on, they delegate to `agent-governance` via an internal
//! mediator and stay fail-closed.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Version that removes the flat `POST /mcp/tools/call` transport.
///
/// The route predates the MCP Streamable HTTP surface and stays mounted until
/// this release. It is advertised on every request (`deprecation` header, a
/// `successor-version` link when `mcp-surface` is built, and one structured
/// warning line), and `docs/guardian-proxy-migration.md` records the route
/// mapping. The removal is a code gate, not a comment: a router built with the
/// v1 transport disabled serves 404 for the route, and a test pins that.
pub const TRANSPORT_V1_REMOVAL_TARGET: &str = "1.0.0";

/// Proxy configuration (deny-unknown-fields for forward compatibility).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProxyConfig {
    /// Address to bind, e.g. `127.0.0.1:8787`.
    pub bind: String,
    /// Upstream to forward allowed calls to, e.g. `http://127.0.0.1:9000`.
    pub upstream: String,
    /// Logical agent id for governance checks.
    pub agent_id: String,
    /// Optional path for hash-chained audit log (JSONL).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit_log: Option<String>,
    /// Explicit host allowlist for the upstream. Empty means "any host except
    /// link-local/metadata and, unless opted in, private/loopback".
    #[serde(default)]
    pub upstream_allowlist: Vec<String>,
    /// Permit loopback/private upstreams (development sidecars).
    #[serde(default)]
    pub allow_private_upstreams: bool,
    /// Optional bearer token required on `GET /metrics`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics_token: Option<String>,
    /// Bearer token required on the mediation ingress (`POST /mcp` and the
    /// deprecated `POST /mcp/tools/call`) when set. `None` leaves the ingress
    /// open, which is the loopback sidecar default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ingress_token: Option<String>,
    /// Optional declarative policy file (YAML, schema version 1) loaded at
    /// startup. When set, parse errors or a missing file fail mediator
    /// construction (fail-closed); when unset the code-embedded defaults
    /// apply (backward compatible).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_file: Option<String>,
    /// Browser origins allowed on the MCP endpoint, matched per RFC 6454
    /// `(scheme, host, port)`. Requests without an `Origin` header always
    /// pass; an empty list disables Origin validation.
    #[serde(default = "default_allowed_origins")]
    pub allowed_origins: Vec<String>,
    /// Refuse an allowed call when its decision cannot be written to the audit
    /// log. Off by default, which keeps the best-effort contract: a failed
    /// append alerts and counts but never changes the decision. Requires
    /// `audit_log`; a denied call is unaffected because it is already refused.
    #[serde(default)]
    pub audit_required: bool,
    /// File holding the shared key that signs request-scoped grants, so the
    /// proxy can verify the grant a protected call carries.
    ///
    /// Required when the policy file declares `protected_tools`, and rejected
    /// when it declares none; the key never travels in a grant, and the file is
    /// the integration point an orchestrator or authenticating gateway shares
    /// with the proxy. See [`crate::grants`] for the trust boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_key_file: Option<String>,
}

/// Loopback browser origins accepted on the MCP endpoint by default.
///
/// Browser clients on other ports must add their exact origin; non-browser
/// MCP clients do not send `Origin` and are unaffected.
pub(crate) fn default_allowed_origins() -> Vec<String> {
    [
        "http://localhost",
        "https://localhost",
        "http://127.0.0.1",
        "https://127.0.0.1",
    ]
    .iter()
    .map(|origin| (*origin).to_string())
    .collect()
}

/// Decision for a proxied tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardDecision {
    /// Forward to upstream.
    Allow,
    /// Deny without forwarding (fail-closed).
    Deny {
        /// Human-readable reason.
        reason: String,
    },
}

/// Governance enforcement mode compiled into this proxy build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GovernanceMode {
    /// `agt-governance` is compiled in; decisions go through the mediator.
    Enforced,
    /// `agt-governance` is not compiled in; well-formed calls are permitted.
    Stub,
}

impl GovernanceMode {
    /// Stable identifier used in diagnostics and reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Enforced => "enforced",
            Self::Stub => "stub",
        }
    }
}

/// Reports the governance mode this build actually implements.
///
/// A default build is a stub: it permits well-formed calls, so no report may
/// treat it as enforcement.
#[must_use]
pub const fn governance_mode() -> GovernanceMode {
    if cfg!(feature = "agt-governance") {
        GovernanceMode::Enforced
    } else {
        GovernanceMode::Stub
    }
}

mod proxy;
pub use proxy::{McpLikeToolCall, ProxyMediator};

mod ssrf;
pub use ssrf::validate_upstream;

mod resolver;

pub mod grants;
pub use grants::{
    CORRELATION_HEADER, GRANT_HEADER, GRANT_TOKEN_VERSION, Grant, GrantOutcome, GrantPolicy,
    MIN_GRANT_KEY_BYTES, ProtectedTool, RequestScope, RevisionEnforcement, read_key_file,
};

mod policy;
pub use policy::{
    Fixture, FixtureSummary, LoadedPolicy, NO_RULE_MATCH_REASON, POLICY_FILE_VERSION, Policy,
    PolicyDecision, Rule, RuleAction, authorize, load_policy, run_fixtures,
};

mod audit_log;
pub use audit_log::{AuditLog, AuditRecord};

mod error;
pub use error::{GuardianError, Result};

mod metrics;
pub use metrics::{MetricsSnapshot, ProxyMetrics};

mod state;
pub use state::AppState;

#[cfg(feature = "mcp-surface")]
pub mod mcp;

mod audit_gate;
mod client_error;
mod server;
pub use server::{
    create_router, create_router_degraded, create_router_with_audit, create_router_with_state,
};

#[cfg(test)]
mod test_support;

#[cfg(test)]
mod tests {
    use super::{GovernanceMode, governance_mode};

    #[cfg(not(feature = "agt-governance"))]
    #[test]
    fn default_build_reports_stub_governance() {
        assert_eq!(governance_mode(), GovernanceMode::Stub);
        assert_eq!(governance_mode().as_str(), "stub");
    }

    #[cfg(feature = "agt-governance")]
    #[test]
    fn governance_build_reports_enforced() {
        assert_eq!(governance_mode(), GovernanceMode::Enforced);
        assert_eq!(governance_mode().as_str(), "enforced");
    }
}
