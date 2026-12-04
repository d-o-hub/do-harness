//! Audit recording for mediated calls, and the opt-in refusal when it fails.

#![forbid(unsafe_code)]

use crate::state::AppState;
use crate::{ForwardDecision, McpLikeToolCall};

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
    decision: &ForwardDecision,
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
    state.audit_last_ok.store(
        outcome == AuditOutcome::Recorded,
        std::sync::atomic::Ordering::Relaxed,
    );
    outcome
}
