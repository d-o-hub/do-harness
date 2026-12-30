//! Mediation logic: fail-closed gate for proxied tool calls.

use std::path::Path;

use axum::http::HeaderMap;

use crate::error::{GuardianError, Result};
use crate::grants::{
    GRANT_CONFLICTING, GRANT_HEADER, GRANT_MALFORMED, GrantPolicy, REQUEST_ID_HEADER, RequestScope,
};
use crate::policy::{LoadedPolicy, PolicyDecision, load_policy};
use crate::ssrf::validate_upstream;
#[cfg(test)]
pub(crate) use crate::ssrf::{parse_ipv4_literal, upstream_host};
use crate::{ForwardDecision, ProxyConfig};

use serde_json::Value;

/// MCP-like tool call intercepted by the proxy.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct McpLikeToolCall {
    /// Tool name.
    pub tool: String,
    /// Optional JSON params.
    pub params: Option<Value>,
    /// Caller identity attribute, set by the transport from the
    /// `X-Do-Harness-Caller-Id` header on the HTTP ingress. Policy `caller`
    /// rules match against it; `None` means an unnamed caller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller: Option<String>,
}

impl McpLikeToolCall {
    /// Creates a new call for an unnamed caller.
    pub fn new(tool: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            tool: tool.into(),
            params,
            caller: None,
        }
    }

    /// Sets the caller identity attribute.
    #[must_use]
    pub fn with_caller(mut self, caller: Option<String>) -> Self {
        self.caller = caller;
        self
    }
}

/// Mediator that decides whether to forward a call.
pub struct ProxyMediator {
    config: ProxyConfig,
    /// Optional declarative policy loaded at startup; `None` keeps the
    /// code-embedded defaults (backward compatible).
    policy: Option<LoadedPolicy>,
    /// Protected-tool mappings plus the key that authenticates their grants;
    /// `None` when the policy protects no tool, which keeps every call on the
    /// policy rules alone.
    grants: Option<GrantPolicy>,
    #[cfg(feature = "agt-governance")]
    gate: AgtGateWrapper,
}

#[cfg(feature = "agt-governance")]
struct AgtGateWrapper {
    client: agent_governance::AgentMeshClient,
}

#[cfg(feature = "agt-governance")]
impl AgtGateWrapper {
    fn new(agent_id: &str) -> Result<Self> {
        let client = agent_governance::AgentMeshClient::new(agent_id)
            .map_err(|err| crate::error::GuardianError::GovernanceInit(err.to_string()))?;
        Ok(Self { client })
    }

    // The `Result` is the fail-closed error channel: an AGT error (or future
    // transport error) must reach the caller so it can deny. Invalid params
    // already deny here as `Ok(false)`.
    #[allow(clippy::unnecessary_wraps)]
    fn check(&self, tool: &str, params: Option<Value>) -> Result<bool> {
        use std::collections::HashMap;
        let context_map: Option<HashMap<String, serde_yaml::Value>> = match params {
            Some(v) => match serde_json::from_value(v) {
                Ok(map) => Some(map),
                Err(_) => return Ok(false),
            },
            None => None,
        };
        let result = self
            .client
            .execute_with_governance(tool, context_map.as_ref());
        Ok(result.allowed)
    }
}

impl ProxyMediator {
    /// Creates a mediator from the given config.
    ///
    /// # Errors
    ///
    /// Returns an error if the upstream is denied by the SSRF policy, a
    /// configured credential is empty, the policy file (when configured)
    /// cannot be loaded or declares an unusable protected-tool mapping, the
    /// protected tools have no grant key (or a key is configured with nothing
    /// protected), the key is too short, or the governance client cannot be
    /// initialized.
    pub fn new(config: ProxyConfig) -> Result<Self> {
        validate_upstream(&config)?;
        validate_credentials(&config)?;
        validate_audit(&config)?;
        let policy = match &config.policy_file {
            Some(path) => Some(load_policy(std::path::Path::new(path))?),
            None => None,
        };
        let grants = load_grants(&config, policy.as_ref())?;
        #[cfg(feature = "agt-governance")]
        {
            let gate = AgtGateWrapper::new(&config.agent_id)?;
            Ok(Self {
                config,
                policy,
                grants,
                gate,
            })
        }
        #[cfg(not(feature = "agt-governance"))]
        {
            Ok(Self {
                config,
                policy,
                grants,
            })
        }
    }

    /// Returns the SHA-256 digest of the loaded policy file, when one is
    /// configured.
    #[must_use]
    pub fn policy_sha256(&self) -> Option<&str> {
        self.policy.as_ref().map(|policy| policy.sha256.as_str())
    }
    /// Returns the bind address from config.
    #[must_use]
    pub fn bind(&self) -> &str {
        &self.config.bind
    }

    /// Returns the upstream from config.
    #[must_use]
    pub fn upstream(&self) -> &str {
        &self.config.upstream
    }

    /// Whether loopback/private upstream addresses are permitted.
    #[must_use]
    pub fn allow_private_upstreams(&self) -> bool {
        self.config.allow_private_upstreams
    }

    /// Whether an allowed call is refused when its audit write fails.
    #[must_use]
    pub fn audit_required(&self) -> bool {
        self.config.audit_required
    }

    /// Returns the browser origins allowed on the MCP endpoint.
    #[must_use]
    pub fn allowed_origins(&self) -> &[String] {
        &self.config.allowed_origins
    }

    /// Whether this deployment enforces request-scoped grants.
    #[must_use]
    pub fn protects_tools(&self) -> bool {
        self.grants.is_some()
    }

    /// Resolves the trusted request scope from the transport headers, at the
    /// current clock.
    ///
    /// Both transports call this, so a granted call is judged identically
    /// whichever route it took. An unconfigured deployment (no protected tool)
    /// ignores the grant header, which keeps existing behaviour.
    #[must_use]
    pub fn request_scope(&self, headers: &HeaderMap, call: &McpLikeToolCall) -> RequestScope {
        self.request_scope_at(headers, call, unix_now())
    }

    /// Resolves the trusted request scope at an explicit clock.
    ///
    /// A header value that is not valid UTF-8 is malformed context, not an
    /// absent one: it fails closed rather than being skipped. Two distinct
    /// values of either trusted header are a conflict, and an asserted request
    /// id must agree with the grant's.
    #[must_use]
    pub fn request_scope_at(
        &self,
        headers: &HeaderMap,
        call: &McpLikeToolCall,
        now: i64,
    ) -> RequestScope {
        let Some(grants) = &self.grants else {
            return RequestScope::without_grant(call);
        };
        let values = match distinct_headers(headers, GRANT_HEADER) {
            Ok(values) => values,
            Err(reason) => return RequestScope::rejected(call, reason),
        };
        let request_ids = match distinct_headers(headers, REQUEST_ID_HEADER) {
            Ok(values) => values,
            Err(reason) => return RequestScope::rejected(call, reason),
        };
        if request_ids.len() > 1 {
            return RequestScope::rejected(call, GRANT_CONFLICTING);
        }
        let request_id = request_ids.first().copied();
        RequestScope::from_outcome(call, grants.resolve(&values, request_id, now))
    }

    /// Decides whether to allow the call with no trusted request context.
    ///
    /// Equivalent to [`Self::decide_with`] against a scope that carried no
    /// grant, so a protected tool is denied here: callers that hold transport
    /// headers must resolve a scope and use [`Self::decide_with`].
    ///
    /// # Errors
    ///
    /// Returns an error if the governance check itself fails; callers must map
    /// that to a deny.
    pub fn decide(&self, call: &McpLikeToolCall) -> Result<ForwardDecision> {
        self.decide_with(call, &RequestScope::without_grant(call))
    }

    /// Decides whether to allow the call inside `scope` (fail-closed).
    ///
    /// One path for both transports: [`crate::policy::authorize`] evaluates the
    /// rules and then binds a protected call to its verified grant, so a policy
    /// `deny`/`ask` is final and only an explicit `allow` can reach — or be
    /// narrowed by — the grant check. An `ask` outcome maps to a deny (there is
    /// no interactive approval channel). Only an explicit allow reaches the
    /// governance gate and maps to [`ForwardDecision::Allow`]; denials, invalid
    /// params, and every error map to [`ForwardDecision::Deny`].
    ///
    /// # Errors
    ///
    /// Returns an error if the governance check itself fails; callers must map
    /// that to a deny.
    // The `Result` stays even in the stub build because the error channel is
    // part of the check contract: AGT errors and future transports surface
    // here, and callers already fail closed on `Err`.
    #[allow(clippy::unnecessary_wraps)]
    pub fn decide_with(
        &self,
        call: &McpLikeToolCall,
        scope: &RequestScope,
    ) -> Result<ForwardDecision> {
        match crate::policy::authorize(
            self.policy.as_ref().map(|loaded| &loaded.policy),
            call,
            scope,
        ) {
            PolicyDecision::Allow => {}
            PolicyDecision::Deny { reason } => return Ok(ForwardDecision::Deny { reason }),
            PolicyDecision::Ask { reason } => {
                return Ok(ForwardDecision::Deny {
                    reason: format!("ask: {reason}"),
                });
            }
        }
        #[cfg(feature = "agt-governance")]
        {
            let allowed = self.gate.check(&call.tool, call.params.clone())?;
            if allowed {
                Ok(ForwardDecision::Allow)
            } else {
                Ok(ForwardDecision::Deny {
                    reason: "denied by governance".to_string(),
                })
            }
        }
        #[cfg(not(feature = "agt-governance"))]
        {
            if let Some(v) = &call.params {
                if !v.is_null() && !v.is_object() {
                    return Ok(ForwardDecision::Deny {
                        reason: "invalid params: expected object".to_string(),
                    });
                }
            }
            Ok(ForwardDecision::Allow)
        }
    }
}

/// Builds the grant policy when the loaded policy protects any tool.
///
/// Protection and its key are all-or-nothing: a protected tool without a key
/// could never verify a grant, and a key with nothing protected would be a
/// configuration that silently does nothing. Both are rejected at startup.
fn load_grants(config: &ProxyConfig, policy: Option<&LoadedPolicy>) -> Result<Option<GrantPolicy>> {
    let protected = policy
        .map(|loaded| &loaded.policy)
        .filter(|policy| policy.protects_tools());
    let Some(protected) = protected else {
        if config.grant_key_file.is_some() {
            return Err(GuardianError::Config(
                "grant_key_file is set but the policy declares no protected_tools; \
                 set both or neither"
                    .to_string(),
            ));
        }
        return Ok(None);
    };
    let path = config.grant_key_file.as_deref().ok_or_else(|| {
        GuardianError::Config(
            "protected_tools need grant_key_file: without the shared key a grant cannot be \
             verified, so every protected call would be denied"
                .to_string(),
        )
    })?;
    GrantPolicy::load(Path::new(path), protected.protected_tools.clone()).map(Some)
}

/// The distinct non-empty values of every `name` header, in sorted order.
///
/// A value that is not valid UTF-8 fails closed with [`GRANT_MALFORMED`]: it is
/// unusable context, never an absent one.
fn distinct_headers<'a>(
    headers: &'a HeaderMap,
    name: &str,
) -> std::result::Result<Vec<&'a str>, &'static str> {
    let mut values = std::collections::BTreeSet::new();
    for value in headers.get_all(name) {
        let Ok(text) = value.to_str() else {
            return Err(GRANT_MALFORMED);
        };
        if !text.trim().is_empty() {
            values.insert(text.trim());
        }
    }
    Ok(values.into_iter().collect())
}

/// Seconds since the Unix epoch, saturating at the bounds of `i64`.
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

/// Rejects an empty bearer token.
///
/// An empty credential would authenticate a caller that sends `Bearer ` with
/// nothing after it, which is only ever a configuration typo.
fn validate_credentials(config: &ProxyConfig) -> Result<()> {
    for (field, value) in [
        ("ingress_token", &config.ingress_token),
        ("metrics_token", &config.metrics_token),
    ] {
        if value.as_deref().is_some_and(str::is_empty) {
            return Err(crate::error::GuardianError::Config(format!(
                "{field} must not be empty"
            )));
        }
    }
    Ok(())
}

/// Rejects `audit_required` without an `audit_log`: there would be nothing to
/// require, and the setting would silently do nothing.
fn validate_audit(config: &ProxyConfig) -> Result<()> {
    if config.audit_required && config.audit_log.is_none() {
        return Err(crate::error::GuardianError::Config(
            "audit_required needs audit_log to be set".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "proxy_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "proxy_grant_tests.rs"]
mod grant_tests;
