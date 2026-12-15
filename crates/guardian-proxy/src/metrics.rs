//! In-memory observability counters for the guardian proxy.
//!
//! Lock-free `AtomicU64` counters; snapshot via `GET /metrics` as JSON.
//! Counters only increase and never affect allow/deny decisions.

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU64, Ordering};

/// Thread-safe proxy counters.
#[derive(Debug, Default)]
pub struct ProxyMetrics {
    allow: AtomicU64,
    deny: AtomicU64,
    mediator_errors: AtomicU64,
    upstream_ok: AtomicU64,
    upstream_failures: AtomicU64,
    audit_write_failures: AtomicU64,
    audit_refused: AtomicU64,
    audit_timeouts: AtomicU64,
    stub_decisions: AtomicU64,
}

/// JSON snapshot of [`ProxyMetrics`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetricsSnapshot {
    /// Allowed decisions.
    pub allow: u64,
    /// Denied decisions (includes mediator errors).
    pub deny: u64,
    /// `decide()` returned `Err` (fail-closed deny).
    pub mediator_errors: u64,
    /// Forwarded calls with upstream response body read.
    pub upstream_ok: u64,
    /// Upstream send/read failures (returned as 502).
    pub upstream_failures: u64,
    /// Best-effort audit appends that failed.
    pub audit_write_failures: u64,
    /// Allowed decisions refused because `audit_required` was set and the
    /// audit write failed. Already included in `allow`.
    pub audit_refused: u64,
    /// Audited decisions whose append passed the audit deadline without a
    /// confirmed write. Counted once per decision; the write may still land.
    pub audit_timeouts: u64,
    /// Decisions taken with the permissive `agt-governance`-off stub.
    pub stub_decisions: u64,
}

impl ProxyMetrics {
    /// Creates zeroed counters.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records an allow decision.
    pub fn inc_allow(&self) {
        self.allow.fetch_add(1, Ordering::Relaxed);
    }

    /// Records a deny decision.
    pub fn inc_deny(&self) {
        self.deny.fetch_add(1, Ordering::Relaxed);
    }

    /// Records a mediator error (always paired with a deny).
    pub fn inc_mediator_error(&self) {
        self.mediator_errors.fetch_add(1, Ordering::Relaxed);
    }

    /// Records a successful upstream forward.
    pub fn inc_upstream_ok(&self) {
        self.upstream_ok.fetch_add(1, Ordering::Relaxed);
    }

    /// Records an upstream send/read failure.
    pub fn inc_upstream_failure(&self) {
        self.upstream_failures.fetch_add(1, Ordering::Relaxed);
    }

    /// Records a failed best-effort audit append.
    pub fn inc_audit_write_failure(&self) {
        self.audit_write_failures.fetch_add(1, Ordering::Relaxed);
    }

    /// Records an allowed call refused because its audit write failed.
    pub fn inc_audit_refused(&self) {
        self.audit_refused.fetch_add(1, Ordering::Relaxed);
    }

    /// Records an append that passed the deadline without a confirmed write.
    pub fn inc_audit_timeout(&self) {
        self.audit_timeouts.fetch_add(1, Ordering::Relaxed);
    }

    /// Records a decision taken by the permissive stub.
    pub fn inc_stub_decision(&self) {
        self.stub_decisions.fetch_add(1, Ordering::Relaxed);
    }

    /// Returns a point-in-time snapshot.
    #[must_use]
    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            allow: self.allow.load(Ordering::Relaxed),
            deny: self.deny.load(Ordering::Relaxed),
            mediator_errors: self.mediator_errors.load(Ordering::Relaxed),
            upstream_ok: self.upstream_ok.load(Ordering::Relaxed),
            upstream_failures: self.upstream_failures.load(Ordering::Relaxed),
            audit_write_failures: self.audit_write_failures.load(Ordering::Relaxed),
            audit_refused: self.audit_refused.load(Ordering::Relaxed),
            audit_timeouts: self.audit_timeouts.load(Ordering::Relaxed),
            stub_decisions: self.stub_decisions.load(Ordering::Relaxed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_counters_snapshot() {
        let m = ProxyMetrics::new();
        m.inc_allow();
        m.inc_allow();
        m.inc_deny();
        m.inc_mediator_error();
        m.inc_upstream_ok();
        m.inc_upstream_failure();
        m.inc_audit_write_failure();
        m.inc_audit_refused();
        m.inc_audit_timeout();
        m.inc_stub_decision();
        let snap = m.snapshot();
        assert_eq!(
            snap,
            MetricsSnapshot {
                allow: 2,
                deny: 1,
                mediator_errors: 1,
                upstream_ok: 1,
                upstream_failures: 1,
                audit_write_failures: 1,
                audit_refused: 1,
                audit_timeouts: 1,
                stub_decisions: 1,
            }
        );
    }

    #[test]
    fn test_snapshot_starts_zeroed() {
        let snap = ProxyMetrics::new().snapshot();
        assert_eq!(snap.allow, 0);
        assert_eq!(snap.deny, 0);
        assert_eq!(snap.upstream_failures, 0);
        assert_eq!(snap.audit_write_failures, 0);
        assert_eq!(snap.audit_timeouts, 0);
    }
}
