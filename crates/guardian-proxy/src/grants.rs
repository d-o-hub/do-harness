//! Request-scoped resource grants for protected tool calls.
//!
//! A protected tool is declared in the policy file (`protected_tools`) with the
//! call arguments that carry its repository, resource, and — for
//! revision-sensitive writes — the approved revision. Such a call is forwarded
//! only when the request also carries a grant the orchestrator signed for
//! exactly that scope, so a broad static `allow` rule can never authorize a
//! different pull request.
//!
//! # Trust boundary
//!
//! The grant arrives in the [`GRANT_HEADER`] request header and is trusted
//! because of its signature, not because of the header: only a holder of the
//! shared key — the orchestrator, or the authenticating gateway in front of the
//! proxy — can mint one, and [`GrantPolicy::resolve`] verifies it before any
//! decision is taken. The proxy must therefore be reachable only through that
//! gateway (a loopback `bind`, or the `ingress_token`). The legacy
//! `X-Do-Harness-Caller-Id` header stays a policy attribute only: it never
//! establishes a principal, and it neither issues nor satisfies a grant.
//!
//! A verified grant narrows permission; it never widens it. The policy
//! `allow` rule, the governance gate, and the audit gate all still apply.

#![forbid(unsafe_code)]

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::McpLikeToolCall;
use crate::error::{GuardianError, Result};
use crate::policy::{PolicyDecision, wildcard_match};

mod scope;
mod token;

pub use scope::{GrantOutcome, RequestScope};
pub use token::{Grant, read_key_file};

use token::verify_token;

/// Request header carrying the signed grant for a protected call.
pub const GRANT_HEADER: &str = "x-do-harness-grant";

/// Response header carrying the request's opaque correlation id.
pub const CORRELATION_HEADER: &str = "x-do-harness-correlation-id";

/// Request header carrying the request id the gateway asserts for this
/// request. Optional; when present it must equal the grant's `request_id`, so a
/// grant cannot be paired with a different request.
pub const REQUEST_ID_HEADER: &str = "x-do-harness-request-id";

/// Version prefix of a grant token; a token of another version is malformed.
pub const GRANT_TOKEN_VERSION: &str = "v1";

/// Minimum accepted shared-key length, in bytes.
///
/// HMAC-SHA256's own block size does not bound a safe key, but a key shorter
/// than the digest is a configuration mistake rather than an intent.
pub const MIN_GRANT_KEY_BYTES: usize = 32;

/// Stable reason: a protected call arrived without a grant.
pub const GRANT_MISSING: &str = "grant missing";

/// Stable reason: the grant token could not be parsed.
pub const GRANT_MALFORMED: &str = "grant malformed";

/// Stable reason: the grant's signature does not verify under the shared key.
pub const GRANT_UNVERIFIED: &str = "grant signature invalid";

/// Stable reason: the grant's expiry has passed (inclusive: a grant valid until
/// `t` is expired at `t`).
pub const GRANT_EXPIRED: &str = "grant expired";

/// Stable reason: the request carried more than one distinct grant.
pub const GRANT_CONFLICTING: &str = "grant context conflict";

/// Stable reason: the grant was issued for another action.
pub const GRANT_SCOPE_ACTION: &str = "grant scope mismatch: action";

/// Stable reason: the grant names a principal this protection does not accept.
pub const GRANT_PRINCIPAL_REJECTED: &str = "grant principal rejected";

/// Stable reason: the grant was issued for another repository.
pub const GRANT_SCOPE_REPOSITORY: &str = "grant scope mismatch: repository";

/// Stable reason: the grant was issued for another resource.
pub const GRANT_SCOPE_RESOURCE: &str = "grant scope mismatch: resource";

/// Stable reason: the grant was issued for another approved revision.
pub const GRANT_SCOPE_REVISION: &str = "grant scope mismatch: revision";

/// Stable reason: the call carries no argument the mapping points at, so the
/// repository cannot be bound.
pub const GRANT_ARGUMENT_REPOSITORY: &str = "grant argument unmapped: repository";

/// Stable reason: the call carries no argument the mapping points at, so the
/// resource cannot be bound.
pub const GRANT_ARGUMENT_RESOURCE: &str = "grant argument unmapped: resource";

/// Stable reason: the call carries no argument the mapping points at, so the
/// expected revision cannot be bound.
pub const GRANT_ARGUMENT_REVISION: &str = "grant argument unmapped: revision";

/// Hex characters of the correlation digest that form the correlation id.
const CORRELATION_ID_CHARS: usize = 32;

/// How a revision-sensitive write enforces its expected revision upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RevisionEnforcement {
    /// The upstream itself refuses the write when the revision it mutates is
    /// no longer the approved one (a conditional update).
    Upstream,
    /// A preflight lookup before the write. Accepted by the schema so the
    /// rejection can name it, never by configuration: a lookup leaves the race
    /// between the check and the mutation open.
    Preflight,
}

/// One protected tool and the arguments that carry its grant scope.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectedTool {
    /// Tool-name pattern (`*` wildcards) this protection applies to.
    pub tool: String,
    /// Action the grant must name; defaults to `tool`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// Verified principals allowed to invoke this tool (`*` wildcards);
    /// defaults to `"*"`. A grant is only ever issued to a principal the
    /// deployment accepts here.
    #[serde(default = "default_principal", skip_serializing_if = "is_wildcard")]
    pub principal: String,
    /// Dotted argument path holding the repository the call addresses.
    pub repository: String,
    /// Dotted argument path holding the resource the call addresses.
    pub resource: String,
    /// Dotted argument path holding the revision the call writes, for a
    /// revision-sensitive tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// How the expected revision is enforced at mutation time; required with
    /// `revision`, and only `upstream` is accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_enforcement: Option<RevisionEnforcement>,
}

impl ProtectedTool {
    /// Action a grant must name for this tool.
    #[must_use]
    pub fn action_name(&self) -> &str {
        self.action.as_deref().unwrap_or(&self.tool)
    }

    /// Whether this protection applies to `tool`.
    #[must_use]
    pub fn covers(&self, tool: &str) -> bool {
        wildcard_match(&self.tool, tool)
    }

    /// Validates one mapping; an unusable mapping is rejected at load time.
    ///
    /// # Errors
    ///
    /// Returns a message naming the first defect: an empty tool pattern or
    /// action, an action that carries wildcards, an argument path that is empty
    /// or carries wildcards, a revision mapping whose enforcement is missing or
    /// is a preflight lookup, or an enforcement declared without a revision
    /// mapping.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.tool.trim().is_empty() {
            return Err("protected tool pattern must not be empty".to_string());
        }
        if self.principal.trim().is_empty() {
            return Err(format!(
                "protected tool '{}' declares an empty principal pattern",
                self.tool
            ));
        }
        let action = self.action_name();
        if action.trim().is_empty() {
            return Err(format!(
                "protected tool '{}' declares an empty action",
                self.tool
            ));
        }
        // A grant names one exact action, so a wildcard action could never be
        // satisfied. The default action is the tool pattern itself, which makes
        // `tool: "repo.*"` without an explicit `action` almost always a
        // mistake: refuse it here rather than at the first live call.
        if action.contains('*') {
            return Err(format!(
                "protected tool '{}' resolves to the wildcard action '{action}'; \
                 declare an exact `action`",
                self.tool
            ));
        }
        validate_argument_path("repository", &self.repository)?;
        validate_argument_path("resource", &self.resource)?;
        match &self.revision {
            Some(path) => {
                validate_argument_path("revision", path)?;
                match self.revision_enforcement {
                    Some(RevisionEnforcement::Upstream) => {}
                    Some(RevisionEnforcement::Preflight) => {
                        return Err(format!(
                            "protected tool '{}' cannot use revision_enforcement `preflight`: \
                             a lookup before the write leaves the race open; use `upstream`",
                            self.tool
                        ));
                    }
                    None => {
                        return Err(format!(
                            "protected tool '{}' maps a revision but declares no \
                             revision_enforcement; only `upstream` is accepted",
                            self.tool
                        ));
                    }
                }
            }
            None if self.revision_enforcement.is_some() => {
                return Err(format!(
                    "protected tool '{}' declares revision_enforcement without a revision mapping",
                    self.tool
                ));
            }
            None => {}
        }
        Ok(())
    }

    /// Binds `call` to the verified grant in `scope`.
    ///
    /// Every mapped field is compared against the exact arguments that will be
    /// forwarded, so a grant issued for one pull request cannot authorize
    /// another. The reasons it denies with are stable constants.
    #[must_use]
    pub fn authorize(&self, call: &McpLikeToolCall, scope: &RequestScope) -> PolicyDecision {
        let grant = match scope.grant() {
            GrantOutcome::NotSupplied => return denied(GRANT_MISSING),
            GrantOutcome::Rejected(reason) => return denied(reason),
            GrantOutcome::Verified(grant) => grant,
        };
        if grant.action != self.action_name() {
            return denied(GRANT_SCOPE_ACTION);
        }
        if !wildcard_match(&self.principal, &grant.principal) {
            return denied(GRANT_PRINCIPAL_REJECTED);
        }
        let Some(repository) = argument_value(call, &self.repository) else {
            return denied(GRANT_ARGUMENT_REPOSITORY);
        };
        if repository != grant.repository {
            return denied(GRANT_SCOPE_REPOSITORY);
        }
        let Some(resource) = argument_value(call, &self.resource) else {
            return denied(GRANT_ARGUMENT_RESOURCE);
        };
        if resource != grant.resource {
            return denied(GRANT_SCOPE_RESOURCE);
        }
        if let Some(path) = &self.revision {
            let Some(revision) = argument_value(call, path) else {
                return denied(GRANT_ARGUMENT_REVISION);
            };
            if Some(revision.as_str()) != grant.revision.as_deref() {
                return denied(GRANT_SCOPE_REVISION);
            }
        }
        PolicyDecision::Allow
    }
}

/// The protected-tool mappings plus the key that authenticates their grants.
#[derive(Debug)]
pub struct GrantPolicy {
    key: Vec<u8>,
    protected: Vec<ProtectedTool>,
}

impl GrantPolicy {
    /// Validates the supplied key and mappings.
    ///
    /// # Errors
    ///
    /// Returns an error when a mapping is unusable (see
    /// [`ProtectedTool::validate`]) or the key is shorter than
    /// [`MIN_GRANT_KEY_BYTES`].
    pub fn new(key: &[u8], protected: Vec<ProtectedTool>) -> Result<Self> {
        validate_protection(&protected).map_err(GuardianError::Config)?;
        if key.len() < MIN_GRANT_KEY_BYTES {
            return Err(GuardianError::Config(format!(
                "grant key must be at least {MIN_GRANT_KEY_BYTES} bytes, got {}",
                key.len()
            )));
        }
        Ok(Self {
            key: key.to_vec(),
            protected,
        })
    }

    /// Reads the shared key from `path` and pairs it with the mappings.
    ///
    /// The key is trimmed of surrounding whitespace, so a secret mounted with a
    /// trailing newline works; an empty file is rejected.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read, or when the key or a
    /// mapping is unusable.
    pub fn load(path: &Path, protected: Vec<ProtectedTool>) -> Result<Self> {
        let key = read_key_file(path)?;
        Self::new(&key, protected)
    }

    /// The mappings in declaration order.
    #[must_use]
    pub fn protected(&self) -> &[ProtectedTool] {
        &self.protected
    }

    /// Resolves the grant a request carried, or why it cannot be used.
    ///
    /// Zero values is a request without a grant; more than one distinct value
    /// is a conflict, never a choice between them. `request_id` is the id the
    /// trusted gateway asserted for this request ([`REQUEST_ID_HEADER`]): when
    /// it is present and disagrees with the grant, the pair is a conflict — a
    /// grant belongs to exactly one request.
    #[must_use]
    pub fn resolve(&self, values: &[&str], request_id: Option<&str>, now: i64) -> GrantOutcome {
        let distinct: std::collections::BTreeSet<&str> = values
            .iter()
            .copied()
            .filter(|value| !value.trim().is_empty())
            .map(str::trim)
            .collect();
        if distinct.is_empty() {
            return GrantOutcome::NotSupplied;
        }
        if distinct.len() > 1 {
            return GrantOutcome::Rejected(GRANT_CONFLICTING);
        }
        match distinct.first() {
            Some(token) => verify_token(token, &self.key, now).bind_request(request_id),
            None => GrantOutcome::NotSupplied,
        }
    }
}

/// Validates a protected-tool list, including its duplicate patterns.
///
/// # Errors
///
/// Returns a message naming the first unusable mapping or the pattern declared
/// twice.
pub(crate) fn validate_protection(protected: &[ProtectedTool]) -> std::result::Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for tool in protected {
        tool.validate()?;
        if !seen.insert(tool.tool.as_str()) {
            return Err(format!(
                "protected tool '{}' is declared twice; one mapping per tool pattern",
                tool.tool
            ));
        }
    }
    Ok(())
}

/// Reads the argument `path` points at as scope text.
///
/// A string is taken as written and a number as its JSON form, so a pull
/// request number carried as `123` binds to the grant's `"123"`; any other
/// shape (or an absent key) cannot be bound.
fn argument_value(call: &McpLikeToolCall, path: &str) -> Option<String> {
    let mut current = call.params.as_ref()?;
    for segment in path.split('.') {
        current = current.get(segment)?;
    }
    match current {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// Rejects an argument mapping that cannot address one value.
fn validate_argument_path(field: &str, path: &str) -> std::result::Result<(), String> {
    if path.is_empty() {
        return Err(format!("protected tool needs a `{field}` argument mapping"));
    }
    if path
        .split('.')
        .any(|segment| segment.is_empty() || segment.contains('*'))
    {
        return Err(format!(
            "protected tool `{field}` mapping '{path}' must be a dotted argument path \
             without wildcards"
        ));
    }
    Ok(())
}

/// Default principal pattern: any verified principal.
fn default_principal() -> String {
    "*".to_string()
}

/// Whether a principal pattern is the default wildcard, so it is omitted when
/// a policy is serialized.
fn is_wildcard(principal: &str) -> bool {
    principal == "*"
}

/// The stable deny decision for `reason`.
fn denied(reason: &'static str) -> PolicyDecision {
    PolicyDecision::Deny {
        reason: reason.to_string(),
    }
}

#[cfg(test)]
#[path = "grants_tests.rs"]
mod tests;
