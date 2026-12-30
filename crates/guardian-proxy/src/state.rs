//! Shared router state for the guardian proxy.

#![forbid(unsafe_code)]

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use axum::http::HeaderMap;

use crate::audit_gate::{AUDIT_DEADLINE, AUDIT_MAX_IN_FLIGHT};
use crate::{AuditLog, ProxyMediator, ProxyMetrics};

/// Upstream request timeout; a hung upstream must not pin a proxy task.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Shared state for the router.
#[derive(Clone)]
pub struct AppState {
    /// Mediator that decides allow/deny; [`None`] in degraded state, where all
    /// calls are denied.
    pub mediator: Option<Arc<ProxyMediator>>,
    /// Upstream base URL.
    pub upstream: String,
    /// HTTP client for forwarding allowed calls.
    pub client: reqwest::Client,
    /// Optional audit log for decision evidence.
    pub audit: Option<Arc<tokio::sync::Mutex<AuditLog>>>,
    /// In-memory observability counters.
    pub metrics: Arc<ProxyMetrics>,
    /// Governance initialization error, when the mediator could not be built.
    /// Set on degraded state so `/health` fails closed (503) and every call is
    /// denied.
    pub init_error: Option<String>,
    /// Bearer token required on `GET /metrics` when set.
    pub metrics_token: Option<String>,
    /// Bearer token required on the mediation ingress when set.
    pub ingress_token: Option<String>,
    /// Browser origins allowed on the MCP endpoint (RFC 6454 match).
    pub allowed_origins: Vec<String>,
    /// Refuse an allowed call whose audit write fails (`audit_required`).
    pub audit_required: bool,
    /// Whether the loaded policy protects any tool, so a request-scoped grant
    /// is required for it. `/health` reports it: a deployment must be able to
    /// see that enforcement is on.
    pub grants_enforced: bool,
    /// Outcome of the most recent audit write; `/health` reports it, and the
    /// next successful write clears it, so it recovers with the disk.
    pub audit_last_ok: Arc<AtomicBool>,
    /// Deadline one audited decision may consume: admission, file lock, append
    /// and `fsync`.
    pub audit_deadline: Duration,
    /// Outstanding audit appends this log allows at once.
    pub audit_slots: Arc<tokio::sync::Semaphore>,
}

impl AppState {
    /// Creates state from a mediator.
    #[must_use]
    pub fn new(mediator: Arc<ProxyMediator>) -> Self {
        let client = match upstream_client(mediator.allow_private_upstreams()) {
            Ok(client) => client,
            Err(err) => return Self::degraded(err.to_string()),
        };
        let upstream = mediator.upstream().to_string();
        let allowed_origins = mediator.allowed_origins().to_vec();
        let audit_required = mediator.audit_required();
        let grants_enforced = mediator.protects_tools();
        Self {
            mediator: Some(mediator),
            upstream,
            client,
            audit: None,
            metrics: Arc::new(ProxyMetrics::new()),
            init_error: None,
            metrics_token: None,
            ingress_token: None,
            allowed_origins,
            audit_required,
            grants_enforced,
            audit_last_ok: Arc::new(AtomicBool::new(true)),
            audit_deadline: AUDIT_DEADLINE,
            audit_slots: Arc::new(tokio::sync::Semaphore::new(AUDIT_MAX_IN_FLIGHT)),
        }
    }

    /// Creates state with audit log.
    #[must_use]
    pub fn with_audit(mediator: Arc<ProxyMediator>, audit: AuditLog) -> Self {
        let client = match upstream_client(mediator.allow_private_upstreams()) {
            Ok(client) => client,
            Err(err) => return Self::degraded(err.to_string()),
        };
        let upstream = mediator.upstream().to_string();
        let allowed_origins = mediator.allowed_origins().to_vec();
        let audit_required = mediator.audit_required();
        let grants_enforced = mediator.protects_tools();
        Self {
            mediator: Some(mediator),
            upstream,
            client,
            audit: Some(Arc::new(tokio::sync::Mutex::new(audit))),
            metrics: Arc::new(ProxyMetrics::new()),
            init_error: None,
            metrics_token: None,
            ingress_token: None,
            allowed_origins,
            audit_required,
            grants_enforced,
            audit_last_ok: Arc::new(AtomicBool::new(true)),
            audit_deadline: AUDIT_DEADLINE,
            audit_slots: Arc::new(tokio::sync::Semaphore::new(AUDIT_MAX_IN_FLIGHT)),
        }
    }

    /// Creates degraded state: no mediator, all calls denied, health 503.
    #[must_use]
    pub fn degraded(error: String) -> Self {
        Self {
            mediator: None,
            upstream: String::new(),
            client: degraded_client(),
            audit: None,
            metrics: Arc::new(ProxyMetrics::new()),
            init_error: Some(error),
            metrics_token: None,
            ingress_token: None,
            allowed_origins: crate::default_allowed_origins(),
            audit_required: false,
            grants_enforced: false,
            audit_last_ok: Arc::new(AtomicBool::new(true)),
            audit_deadline: AUDIT_DEADLINE,
            audit_slots: Arc::new(tokio::sync::Semaphore::new(AUDIT_MAX_IN_FLIGHT)),
        }
    }

    /// Overrides the audit deadline this state charges one decision.
    #[must_use]
    pub fn with_audit_deadline(mut self, deadline: Duration) -> Self {
        self.audit_deadline = deadline;
        self
    }

    /// Returns true when the request may use the mediation ingress.
    ///
    /// An unset `ingress_token` disables the check.
    #[must_use]
    pub fn ingress_authorized(&self, headers: &HeaderMap) -> bool {
        token_authorized(self.ingress_token.as_deref(), headers)
    }

    /// Returns true when the request may read `GET /metrics`.
    ///
    /// An unset `metrics_token` disables the check.
    #[must_use]
    pub fn metrics_authorized(&self, headers: &HeaderMap) -> bool {
        token_authorized(self.metrics_token.as_deref(), headers)
    }
}

/// Shared bearer rule: unset disables the check, empty denies every caller.
fn token_authorized(expected: Option<&str>, headers: &HeaderMap) -> bool {
    match expected {
        None => true,
        Some("") => false,
        // Plain comparison mirrors the check this replaced: the proxy is a
        // loopback development sidecar and no timing side channel is claimed.
        Some(expected) => bearer(headers).is_some_and(|presented| presented == expected),
    }
}

/// Extracts the credential from `Authorization: Bearer <token>`.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}

/// Builds the upstream client with a finite timeout.
///
/// Fail-closed: a builder failure (TLS backend or resolver initialization) is
/// returned so the forwarding constructors can serve degraded state instead of
/// forwarding without [`REQUEST_TIMEOUT`]. There is deliberately no fallback to
/// [`reqwest::Client::new`] here — it carries no timeout at all and panics on
/// the same failure, so it would only have hidden the loss of the timeout.
pub(crate) fn upstream_client(allow_private: bool) -> crate::error::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        // Fail-closed SSRF: the configured upstream is validated syntactically,
        // but reqwest follows up to 10 redirects by default, so an allowed host
        // answering `302 -> http://169.254.169.254/` would be followed to a
        // target the guard never saw. Refuse to follow redirects at all.
        .redirect(reqwest::redirect::Policy::none())
        // Connect-time half of the guard: a hostname is judged by the
        // addresses it resolves to, not by its spelling.
        .dns_resolver(std::sync::Arc::new(crate::resolver::GuardedResolver::new(
            allow_private,
        )))
        .build()
        .map_err(|err| {
            crate::error::GuardianError::Config(format!("upstream client build failed: {err}"))
        })
}

/// Builds the client for degraded state, which never forwards.
///
/// Degraded state denies every call before the upstream is reached, so this
/// client is inert: its timeout never governs a request. The timed client is
/// still preferred when it builds. If it cannot, [`reqwest::Client::new`] hits
/// the identical TLS/resolver failure and panics — the same terminal outcome as
/// the timed builder, since a non-`Option` client field has no safer value to
/// fall back to.
fn degraded_client() -> reqwest::Client {
    match upstream_client(false) {
        Ok(client) => client,
        Err(err) => {
            eprintln!("guardian-proxy: degraded client build failed ({err})");
            reqwest::Client::new()
        }
    }
}
