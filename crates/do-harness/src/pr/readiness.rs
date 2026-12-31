//! Deterministic PR merge readiness inspection (#240, #466).
//!
//! Evaluates:
//! - Merge state (`mergeStateStatus`, `mergeable`), PR state, draft and labels
//! - CI check runs and commit statuses through the typed classifier
//! - Reviews, review threads, issue comments and durable dispositions (#469)
//! - Findings provenance against the verified base baseline (#470)
//! - Server merge policy drift (#467)
//! - Read-only ancestry of the captured `(base, head)` commit pair
//!
//! The merge authority is [`model::Authorization`]; `ready` is presentation.

use std::path::Path;

use anyhow::{Context, Result};

use super::ancestry;
use super::gh;
use super::policy_source;
#[allow(unused_imports)]
pub use super::waiver_comment::{CodecovStatus, CodecovSummary, WaiverAuditRecord};
use crate::CliError;
use crate::report::Format;

/// Logins that post Codecov's own report comments: the app (`codecov[bot]`),
/// the legacy bot user (`codecov`), and the comment-bot account.
const CODECOV_AUTHORS: [&str; 3] = ["codecov", "codecov[bot]", "codecov-commenter"];

/// Attempts allowed before a snapshot that keeps moving is declared unstable.
const MAX_SNAPSHOT_ATTEMPTS: usize = 3;

pub(crate) fn is_codecov_author(login: &str) -> bool {
    CODECOV_AUTHORS.contains(&login)
}

/// Logins this harness documents as dependency bots without needing a `[bot]`
/// suffix (#514). The set stays deliberately small: the authoritative signal is
/// `GitHub`'s own `is_bot` flag, not a longer name list.
const DEPENDENCY_BOT_LOGINS: [&str; 2] = ["dependabot", "renovate"];

/// Prefix `gh` uses for an App author: `gh pr list --json author` reports
/// `app/dependabot`, not `dependabot`.
const APP_LOGIN_PREFIX: &str = "app/";

/// Whether `login` is a bot account: `GitHub` Apps (`[bot]` suffix, or the
/// `app/<slug>` form `gh` reports for an App-authored PR) and the documented
/// dependency bots.
///
/// The `app/` prefix is stripped before any name comparison, so
/// `app/dependabot` and `dependabot[bot]` classify alike while
/// `dependabot-helper` and `notdependabot` do not — the match is a whole login,
/// never a substring.
pub(crate) fn is_bot_login(login: &str) -> bool {
    let login = login.trim();
    let name = login.strip_prefix(APP_LOGIN_PREFIX).unwrap_or(login);
    name.ends_with("[bot]") || DEPENDENCY_BOT_LOGINS.contains(&name)
}

/// Whether an author is a bot, honouring the server-declared flag first.
///
/// `gh` reports `is_bot: true` authoritatively for App and bot accounts, which
/// covers accounts whose login matches none of the documented name forms. The
/// name predicate is the fallback for payloads that omit the field.
#[must_use]
pub(crate) fn is_bot_author(login: &str, server_is_bot: bool) -> bool {
    server_is_bot || is_bot_login(login)
}

#[cfg(test)]
mod tests;

mod authorization;
mod collect;
mod digest;
mod model;
mod reason;
mod receipt;
mod scope;

#[allow(unused_imports)]
pub use authorization::{
    Authorization, AuthorizationDecision, AuthorizationReason, HELD_LABELS, MergeReceipt,
    ReceiptVerdict, codes, extract_receipt, validate_receipt,
};
#[allow(unused_imports)]
pub use model::{
    ActionableComment, CancelledCheck, CheckSummary, ConversationSummary, FailedCheck,
    FindingsSummary, MergeState, ReadinessReport, UnresolvedThread,
};
pub use scope::{EvidenceScope, MERGE_OPERATION};

use collect::{evaluate_checks, evaluate_conversations, evaluate_findings_block};

/// Evaluates merge readiness for PR `number` under `scope`.
///
/// # Errors
///
/// Returns an error when querying `GitHub` fails.
#[allow(dead_code)]
pub fn evaluate(root: &Path, number: u64, scope: &EvidenceScope) -> Result<ReadinessReport> {
    evaluate_with_receipt(root, number, scope, None)
}

/// Evaluates readiness, optionally requiring a previously issued receipt.
///
/// With `expected`, the report's authorization must match the supplied
/// receipt: the snapshot is recomputed from scratch and compared, so the file
/// can only prove that nothing moved, never that something was allowed. The
/// receipt also has to have been issued for the same `scope`, so a policy that
/// changed while the snapshot was being collected is a refusal rather than a
/// detail nobody compared (#880).
///
/// # Errors
///
/// Returns an error when querying `GitHub` fails or the receipt file cannot be
/// read.
#[allow(clippy::too_many_lines)]
pub fn evaluate_with_receipt(
    root: &Path,
    number: u64,
    scope: &EvidenceScope,
    expected: Option<&Path>,
) -> Result<ReadinessReport> {
    let supplied = match expected {
        Some(path) => Some(
            std::fs::read_to_string(path)
                .with_context(|| format!("failed to read receipt file {}", path.display()))?,
        ),
        None => None,
    };
    // Expiry is judged when validation begins, not when its own collection
    // finishes: revalidation costs as much as generation, so a clock read after
    // it would consume the receipt's whole lifetime on a slow repository.
    let validation_started_unix = authorization::now_unix();

    let mut last_moved: Option<String> = None;
    for attempt in 0..MAX_SNAPSHOT_ATTEMPTS {
        let attempt_started_unix = authorization::now_unix();
        let view = gh::readiness_view(root, number)?;
        let mut blockers = Vec::new();

        // 1. Merge state
        if view.merge_state_status != "CLEAN" {
            blockers.push(format!(
                "merge state is '{}' (expected 'CLEAN')",
                view.merge_state_status
            ));
        }
        if view.mergeable != "MERGEABLE" {
            blockers.push(format!(
                "mergeability is '{}' (expected 'MERGEABLE')",
                view.mergeable
            ));
        }
        let conflicts = view.merge_state_status == "DIRTY" || view.mergeable == "CONFLICTING";
        let merge_state = MergeState {
            status: view.merge_state_status.clone(),
            mergeable: view.mergeable.clone(),
            auto_merge: view.auto_merge_request.is_some(),
        };

        // 2. Review decision
        if let Some(decision) = &view.review_decision {
            if decision == "CHANGES_REQUESTED" {
                blockers.push("review decision is 'CHANGES_REQUESTED'".to_owned());
            } else if decision == "REVIEW_REQUIRED" {
                blockers.push("review decision is 'REVIEW_REQUIRED'".to_owned());
            }
        }

        // 3. Checks, 4. conversations, 5. findings
        let resolved_policy = policy_source::resolve(root, &view.base_ref_name);
        let checks = evaluate_checks(
            root,
            number,
            &view.head_ref_oid,
            conflicts,
            &resolved_policy,
            &mut blockers,
        )?;
        let (conversations, codecov) =
            evaluate_conversations(root, number, &view, &checks, &mut blockers)?;
        let findings = evaluate_findings_block(root, &view, &mut blockers);

        // 6. Enforce pinned publishers even when local check settings omit them.
        let policy_warnings = resolved_policy.warnings.clone();
        let rule_violations = crate::pr::rules::gate(
            resolved_policy.required.as_deref().unwrap_or_default(),
            &checks.entries,
        );
        let ancestry_proof = ancestry::compare(root, &view.base_ref_oid, &view.head_ref_oid).ok();

        // 7. Re-read the mutable refs: a snapshot that moved is not a snapshot.
        let recheck = gh::readiness_view(root, number)
            .context("failed to recheck PR state after metadata collection")?;
        let moved = recheck.head_ref_oid != view.head_ref_oid
            || recheck.base_ref_oid != view.base_ref_oid
            || recheck.review_decision != view.review_decision
            || recheck.base_ref_name != view.base_ref_name
            || recheck.head_ref_name != view.head_ref_name
            || recheck.url != view.url
            || recheck.auto_merge_request != view.auto_merge_request
            || recheck.state != view.state
            || recheck.is_draft != view.is_draft
            || recheck.merge_state_status != view.merge_state_status
            || recheck.mergeable != view.mergeable
            || recheck
                .labels
                .iter()
                .map(|l| &l.name)
                .ne(view.labels.iter().map(|l| &l.name));
        if moved {
            let message = format!(
                "PR state moved during inspection (head {} -> {}, base {} -> {})",
                view.head_ref_oid, recheck.head_ref_oid, view.base_ref_oid, recheck.base_ref_oid
            );
            if attempt + 1 < MAX_SNAPSHOT_ATTEMPTS {
                last_moved = Some(message);
                continue;
            }
            let authorization = authorization::unstable(message);
            return Ok(ReadinessReport {
                pr: number,
                head_ref_oid: view.head_ref_oid.clone(),
                collection_complete: false,
                ready: false,
                merge_state,
                checks,
                conversations,
                codecov,
                findings,
                authorization,
                blockers,
                warnings: Vec::new(),
            });
        }

        // 8. Authorization
        let now_unix = authorization::now_unix();
        let generation_seconds = now_unix.saturating_sub(attempt_started_unix).max(0);
        let inputs = authorization::SnapshotInputs {
            generation_seconds,
            pr: number,
            view: &view,
            merge_state: &merge_state,
            checks: &checks,
            conversations: &conversations,
            findings: &findings,
            scope,
            policy: &resolved_policy,
            rule_violations: &rule_violations,
            ancestry: ancestry_proof.as_ref(),
            now_unix,
        };
        let authorization = authorization::authorize(&inputs);
        let authorization = match supplied.as_deref() {
            Some(document) => authorization::apply_expected_receipt(
                authorization,
                document,
                validation_started_unix,
            ),
            None => authorization,
        };

        let ready = authorization.decision == AuthorizationDecision::MergeAllowed;
        return Ok(ReadinessReport {
            pr: number,
            head_ref_oid: view.head_ref_oid.clone(),
            collection_complete: conversations.complete,
            ready,
            merge_state,
            checks,
            conversations,
            codecov,
            findings,
            authorization,
            blockers,
            warnings: policy_warnings,
        });
    }

    anyhow::bail!(
        "{}",
        last_moved.unwrap_or_else(|| {
            format!("failed to obtain a stable snapshot after {MAX_SNAPSHOT_ATTEMPTS} attempts")
        })
    )
}

/// Runs the ready command and prints the report in `format`.
///
/// Returns `Ok(())` when the authorization is `MERGE_ALLOWED`.
///
/// # Errors
///
/// Returns [`CliError::Usage`] (exit 2) when the snapshot or a supplied receipt
/// cannot be judged, and [`CliError::Verify`] (exit 1) when a known blocker
/// prevents merging.
pub fn run(
    root: &Path,
    number: u64,
    expected_receipt: Option<&Path>,
    format: Format,
) -> std::result::Result<(), CliError> {
    // Resolved before the first `gh` call, on the same typed resolver the sweep
    // executes: a receipt must not name an eligibility rule the write path
    // would apply differently, and an unreadable declaration is a configuration
    // error rather than a silently narrower decision (#953).
    let scope = EvidenceScope::merge(root).map_err(CliError::Usage)?;
    let report =
        evaluate_with_receipt(root, number, &scope, expected_receipt).map_err(CliError::Usage)?;
    match format {
        Format::Json => println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| CliError::Verify(e.into()))?
        ),
        Format::Text => print_text(&report),
    }
    match report.authorization.decision {
        AuthorizationDecision::MergeAllowed => Ok(()),
        AuthorizationDecision::Blocked => Err(CliError::Verify(anyhow::anyhow!(
            "PR {number} is not ready to merge ({} blocker(s))",
            report.authorization.reasons.len()
        ))),
        AuthorizationDecision::Unknown => Err(CliError::Usage(anyhow::anyhow!(
            "PR {number} merge authorization is indeterminate ({} reason(s)): {}",
            report.authorization.reasons.len(),
            summarise_reasons(&report.authorization.reasons)
        ))),
    }
}

/// Joins up to three reason codes and messages for a one-line failure.
fn summarise_reasons(reasons: &[AuthorizationReason]) -> String {
    reasons
        .iter()
        .take(3)
        .map(|reason| format!("[{}] {}", reason.code, reason.message))
        .collect::<Vec<_>>()
        .join("; ")
}

fn print_text(report: &ReadinessReport) {
    let headline = if report.ready { "READY" } else { "NOT READY" };
    println!("pr {}: merge readiness: {headline}", report.pr);
    println!(
        "  authorization: {} ({} blocker(s))",
        report.authorization.decision.as_str(),
        report.authorization.reasons.len()
    );
    println!(
        "  merge-state: {} (mergeable: {})",
        report.merge_state.status, report.merge_state.mergeable
    );
    println!(
        "  checks: {} passed, {} cancelled, {} failed, {} pending, {} skipped",
        report.checks.passed,
        report.checks.cancelled.len(),
        report.checks.failed.len(),
        report.checks.pending.len(),
        report.checks.skipped,
    );
    println!("  checks verdict: {}", report.checks.verdict);
    if report.checks.incomplete {
        println!(
            "  checks are INCOMPLETE: merge conflicts stop workflow checks from being scheduled"
        );
    }
    for c in &report.checks.cancelled {
        println!("    CANCELLED: {} -> {}", c.name, c.rerun_command);
    }
    for f in &report.checks.failed {
        println!("    FAIL: {}", f.name);
    }
    for p in &report.checks.pending {
        println!("    PENDING: {p}");
    }
    for u in &report.checks.unknown {
        println!("    UNKNOWN: {u}");
    }

    println!(
        "  conversations: {} unresolved thread(s), {} actionable comment(s), {} needing triage",
        report.conversations.unresolved_threads.len(),
        report.conversations.actionable_comments.len(),
        report.conversations.needs_triage.len()
    );
    for t in &report.conversations.unresolved_threads {
        let loc = t.path.as_deref().unwrap_or("diff");
        let outdated = if t.is_outdated { " (outdated)" } else { "" };
        println!(
            "    UNRESOLVED{outdated}: {loc} by {}: \"{}\"",
            t.author, t.excerpt
        );
    }
    for c in &report.conversations.actionable_comments {
        println!("    ACTIONABLE: {}: \"{}\"", c.author, c.excerpt);
    }
    println!(
        "  findings: {} total ({} introduced, {} regressed, {} pre-existing, {} untracked)",
        report.findings.total,
        report.findings.introduced,
        report.findings.regressed,
        report.findings.pre_existing,
        report.findings.untracked
    );

    if let Some(receipt) = &report.authorization.receipt {
        println!(
            "  receipt: {} for {} under {} ({}) (expires at unix {}, snapshot {})",
            receipt.pr,
            receipt.operation,
            receipt.author_policy,
            receipt.author_policy_source,
            receipt.expires_at_unix,
            receipt.snapshot_sha256
        );
    }
    if !report.blockers.is_empty() {
        println!("blockers:");
        for blocker in &report.blockers {
            println!("  - {blocker}");
        }
    }
    if !report.authorization.reasons.is_empty() {
        println!("authorization reasons:");
        for reason in &report.authorization.reasons {
            println!("  - [{}] {}", reason.code, reason.message);
            if let Some(step) = &reason.next_step {
                println!("    next: {step}");
            }
        }
    }
}
