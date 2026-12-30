//! The trusted request scope a decision is taken in.
//!
//! One scope carries both what a request proved about itself (its verified
//! grant) and the opaque id its records are correlated by, so neither transport
//! can build a decision from a different set of facts.

#![forbid(unsafe_code)]

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::McpLikeToolCall;
use do_harness_types::canonical_value;

use super::{CORRELATION_ID_CHARS, Grant};

/// What a request carried as its grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrantOutcome {
    /// The request carried no grant.
    NotSupplied,
    /// A grant was supplied but cannot be used; the value is the stable reason.
    Rejected(&'static str),
    /// A signature-verified, unexpired grant.
    Verified(Grant),
}

impl GrantOutcome {
    /// Binds a verified grant to the request id the gateway asserted.
    ///
    /// A grant belongs to exactly one request, so a pair that disagrees is a
    /// conflict rather than a choice: the resolution fails closed. With no
    /// asserted id there is nothing to contradict, and the verified grant
    /// stands.
    #[must_use]
    pub(crate) fn bind_request(self, request_id: Option<&str>) -> Self {
        match (self, request_id) {
            (Self::Verified(grant), Some(request_id))
                if !request_id.is_empty() && request_id != grant.request_id =>
            {
                Self::Rejected(crate::grants::GRANT_CONFLICTING)
            }
            (outcome, _) => outcome,
        }
    }
}

/// The trusted context a decision is taken in.
///
/// Built by the transport from the request headers, so both transports share
/// one decision path: [`crate::policy::authorize`] sees the same scope whether
/// the call arrived over the MCP surface or the deprecated flat route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestScope {
    correlation_id: String,
    grant: GrantOutcome,
}

impl RequestScope {
    /// A scope with no trusted context: the request carried no grant.
    #[must_use]
    pub fn without_grant(call: &McpLikeToolCall) -> Self {
        Self {
            correlation_id: correlation_id(None, call),
            grant: GrantOutcome::NotSupplied,
        }
    }

    /// A scope from a grant whose signature already verified, re-checking the
    /// fields and the expiry at `now`.
    ///
    /// This is the trusted-context constructor an embedded caller (an offline
    /// fixture, an in-process test) uses in place of a token: it applies the
    /// same post-signature checks [`GrantPolicy::resolve`] applies.
    #[must_use]
    pub fn from_grant(call: &McpLikeToolCall, grant: Grant, now: i64) -> Self {
        match grant.check(now) {
            Ok(()) => Self {
                correlation_id: correlation_id(Some(&grant), call),
                grant: GrantOutcome::Verified(grant),
            },
            Err(reason) => Self::rejected(call, reason),
        }
    }

    /// A scope whose grant resolution already failed, carrying its reason.
    #[must_use]
    pub(crate) fn rejected(call: &McpLikeToolCall, reason: &'static str) -> Self {
        Self {
            correlation_id: correlation_id(None, call),
            grant: GrantOutcome::Rejected(reason),
        }
    }

    /// A scope wrapping an outcome [`GrantPolicy::resolve`] already decided.
    #[must_use]
    pub(crate) fn from_outcome(call: &McpLikeToolCall, grant: GrantOutcome) -> Self {
        let verified = match &grant {
            GrantOutcome::Verified(verified) => Some(verified),
            _ => None,
        };
        Self {
            correlation_id: correlation_id(verified, call),
            grant,
        }
    }

    /// Opaque id correlating every record and response of this request.
    #[must_use]
    pub fn correlation_id(&self) -> &str {
        &self.correlation_id
    }

    /// Binds this scope to the request id the gateway asserted, re-deriving
    /// nothing: a conflict turns the grant into a rejection.
    #[must_use]
    pub fn with_request_id(self, request_id: Option<&str>) -> Self {
        let grant = self.grant.bind_request(request_id);
        Self {
            correlation_id: self.correlation_id,
            grant,
        }
    }

    /// The grant this request carried, or why it could not be used.
    #[must_use]
    pub fn grant(&self) -> &GrantOutcome {
        &self.grant
    }

    /// The verified principal, when the request carried a usable grant.
    #[must_use]
    pub fn principal(&self) -> Option<&str> {
        match &self.grant {
            GrantOutcome::Verified(grant) => Some(&grant.principal),
            _ => None,
        }
    }
}

/// Derives the request's opaque correlation id.
///
/// The id is a truncated SHA-256 over the tool, its arguments, and — when the
/// request carried a verified grant — the grant's scope. It is stable across a
/// retry of the same request and reveals nothing on its own, so an operator can
/// correlate a client report with the audit ledger without the ledger holding
/// the token, the principal, or the request id.
fn correlation_id(grant: Option<&Grant>, call: &McpLikeToolCall) -> String {
    let mut binding = serde_json::Map::new();
    binding.insert(
        "params".to_string(),
        call.params.clone().unwrap_or(Value::Null),
    );
    binding.insert("tool".to_string(), Value::String(call.tool.clone()));
    if let Some(grant) = grant {
        for (key, value) in [
            ("action", &grant.action),
            ("principal", &grant.principal),
            ("repository", &grant.repository),
            ("request_id", &grant.request_id),
            ("resource", &grant.resource),
        ] {
            binding.insert(key.to_string(), Value::String(value.clone()));
        }
        if let Some(revision) = &grant.revision {
            binding.insert("revision".to_string(), Value::String(revision.clone()));
        }
    }
    let canonical = canonical_value(&Value::Object(binding)).unwrap_or_default();
    hex::encode(Sha256::digest(canonical.as_bytes()))
        .chars()
        .take(CORRELATION_ID_CHARS)
        .collect()
}
