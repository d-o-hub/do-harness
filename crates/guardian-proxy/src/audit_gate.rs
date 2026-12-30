//! Audit recording for mediated calls, and the opt-in refusal when it fails.
//!
//! A stalled audit path must not hold a caller: the append is bounded by
//! [`AUDIT_DEADLINE`], and at most [`AUDIT_MAX_IN_FLIGHT`] appends are
//! outstanding per log, so an unhelpful filesystem costs one deadline of
//! latency instead of a growing queue of blocked workers.

#![forbid(unsafe_code)]

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::state::AppState;
use crate::{ForwardDecision, McpLikeToolCall};

/// Deadline for one audited decision: admission to the audit path, the file
/// lock, the append and its `fsync`.
pub(crate) const AUDIT_DEADLINE: Duration = Duration::from_secs(5);

/// Audit appends one log may have outstanding at once. A worker that has not
/// returned keeps its slot, so a stalled append cannot accumulate new work per
/// call.
pub(crate) const AUDIT_MAX_IN_FLIGHT: usize = 8;

/// Whether a decision reached the audit log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuditOutcome {
    /// No log is configured.
    NotConfigured,
    /// The record was appended.
    Recorded,
    /// The append failed for a confirmed reason; nothing was written.
    Failed,
    /// The deadline passed before the append was confirmed. The write may still
    /// land later, so an uncertain append is never retried and never treated as
    /// permission.
    TimedOut,
}

impl AuditOutcome {
    /// True when the caller holds no record for this decision.
    fn unconfirmed(self) -> bool {
        matches!(self, Self::Failed | Self::TimedOut)
    }
}

/// True when an allowed call must be refused: `audit_required` is set and its
/// decision was not recorded. Counts the refusal. A denied call never needs
/// this, because it is already refused.
pub(crate) fn refuse_unaudited(state: &AppState, outcome: AuditOutcome) -> bool {
    let refuse = state.audit_required && outcome.unconfirmed();
    if refuse {
        state.metrics.inc_audit_refused();
    }
    refuse
}

/// Generic client message for a call refused over a failed audit write; the
/// cause is logged server-side by [`record_audit`].
pub(crate) const AUDIT_REFUSED_MESSAGE: &str = "audit unavailable; call refused";

/// Appends the decision for `call`, carrying the request's opaque correlation
/// id (never the grant, token, or principal it came from).
pub(crate) async fn record_audit(
    state: &AppState,
    call: &McpLikeToolCall,
    decision: &ForwardDecision,
    correlation_id: Option<&str>,
) -> AuditOutcome {
    let Some(audit) = state.audit.clone() else {
        return AuditOutcome::NotConfigured;
    };
    let call = call.clone();
    let decision = decision.clone();
    let correlation_id = correlation_id.map(str::to_string);
    let policy_sha256 = state
        .mediator
        .as_ref()
        .and_then(|mediator| mediator.policy_sha256())
        .map(str::to_owned);
    let slots = Arc::clone(&state.audit_slots);
    let deadline = state.audit_deadline;
    let expiry = Instant::now() + deadline;

    let work = async move {
        // Admission is charged to the same deadline, and the permit travels
        // into the worker: Tokio cannot abort a started blocking task, so the
        // slot is returned only when that task actually exits.
        let Ok(permit) = slots.acquire_owned().await else {
            return AuditOutcome::Failed;
        };
        let joined = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut guard = audit.blocking_lock();
            guard.append_within(
                &call,
                &decision,
                policy_sha256.as_deref(),
                correlation_id.as_deref(),
                Some(expiry),
            )
        })
        .await;
        match joined {
            Ok(Ok(Some(_record))) => AuditOutcome::Recorded,
            Ok(Ok(None)) => AuditOutcome::TimedOut,
            Ok(Err(err)) => {
                eprintln!("guardian-proxy: ALERT: audit append failed: {err}");
                AuditOutcome::Failed
            }
            Err(join_err) => {
                eprintln!("guardian-proxy: ALERT: audit task failed: {join_err}");
                AuditOutcome::Failed
            }
        }
    };

    let outcome = match tokio::time::timeout(deadline, work).await {
        Ok(outcome) => outcome,
        Err(_elapsed) => AuditOutcome::TimedOut,
    };
    match outcome {
        AuditOutcome::Recorded | AuditOutcome::NotConfigured => {}
        AuditOutcome::Failed => state.metrics.inc_audit_write_failure(),
        AuditOutcome::TimedOut => state.metrics.inc_audit_timeout(),
    }
    // Last write wins, not a latch: a later confirmed append clears it.
    state
        .audit_last_ok
        .store(outcome == AuditOutcome::Recorded, Ordering::Relaxed);
    outcome
}
