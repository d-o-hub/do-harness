//! Receipt construction, validation, and application.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::authorization::SnapshotInputs;
use super::digest::{checks_digest, conversations_digest, findings_digest, hash_field, sha256_hex};
use super::model::ReadinessReport;
use super::reason::{
    Authorization, AuthorizationDecision, AuthorizationReason, MAX_RECEIPT_LIFETIME_SECONDS,
    MergeReceipt, RECEIPT_LIFETIME_SECONDS, RECEIPT_SCHEMA_VERSION, codes,
};

/// Lifetime a receipt may carry for a collection that took `generation` seconds.
///
/// The floor is the documented 60-second contract; the ceiling keeps a
/// pathological API call from widening the reuse window without bound. A
/// generation of zero still yields the floor.
fn receipt_lifetime_seconds(generation: i64) -> i64 {
    generation
        .max(0)
        .saturating_mul(2)
        .clamp(RECEIPT_LIFETIME_SECONDS, MAX_RECEIPT_LIFETIME_SECONDS)
}

/// The one validation that resolves a stale-evidence verdict (#880).
///
/// Named as a command because that is what the operator has to run: the answer
/// is a *new* snapshot, never the old approval carried onto a new revision.
fn refresh_step(pr: u64) -> String {
    format!(
        "re-run `do-harness pr ready {pr} --format json` and review the new snapshot before \
         approving again"
    )
}

#[allow(clippy::too_many_lines)] // one assignment per receipt field, in wire order
pub(super) fn build_receipt(inputs: &SnapshotInputs<'_>) -> MergeReceipt {
    let mut labels: Vec<String> = inputs
        .view
        .labels
        .iter()
        .map(|label| label.name.clone())
        .collect();
    labels.sort();

    let checks_sha256 = checks_digest(inputs.checks);
    let conversations_sha256 = conversations_digest(inputs.conversations);
    let findings_sha256 = findings_digest(inputs.findings);
    let policy_revision = inputs
        .policy
        .revision
        .clone()
        .unwrap_or_else(|| "absent".to_owned());
    let policy_identity = inputs
        .policy
        .identity
        .clone()
        .unwrap_or_else(|| "absent".to_owned());
    let operation = inputs.scope.operation.to_owned();
    let repository = repository_of(inputs);
    let author_policy = inputs.scope.author_policy.as_str().to_owned();
    let author_policy_source = inputs.scope.author_policy_source.as_str().to_owned();
    let (ancestry, ancestry_base, ancestry_merge_base) = match inputs.ancestry {
        Some(proof) => (
            proof.decision.as_str().to_owned(),
            proof.base_commit_sha.clone(),
            proof.merge_base_sha.clone(),
        ),
        None => ("unknown".to_owned(), String::new(), String::new()),
    };

    let mut hasher = Sha256::new();
    let pairs: BTreeMap<&str, String> = BTreeMap::from([
        ("pr", inputs.pr.to_string()),
        ("operation", operation.clone()),
        ("repository", repository.clone()),
        ("base_ref_name", inputs.view.base_ref_name.clone()),
        ("base_ref_oid", inputs.view.base_ref_oid.clone()),
        ("head_ref_name", inputs.view.head_ref_name.clone()),
        ("head_ref_oid", inputs.view.head_ref_oid.clone()),
        (
            "head_repository",
            inputs
                .view
                .head_repository
                .as_ref()
                .map_or_else(|| "-".to_owned(), |repo| repo.name_with_owner.clone()),
        ),
        ("state", inputs.view.state.clone()),
        ("is_draft", inputs.view.is_draft.to_string()),
        ("labels", labels.join(",")),
        ("mergeable", inputs.merge_state.mergeable.clone()),
        ("merge_state_status", inputs.merge_state.status.clone()),
        ("auto_merge", inputs.merge_state.auto_merge.to_string()),
        (
            "review_decision",
            inputs
                .view
                .review_decision
                .clone()
                .unwrap_or_else(|| "-".to_owned()),
        ),
        ("checks", checks_sha256.clone()),
        ("conversations", conversations_sha256.clone()),
        ("findings", findings_sha256.clone()),
        // The identity, not the raw revision: a comment in the overlay must not
        // invalidate evidence that still describes the same policy.
        ("policy_identity", policy_identity.clone()),
        ("author_policy", author_policy.clone()),
        ("author_policy_source", author_policy_source.clone()),
        (
            "policy_source",
            match inputs.policy.source {
                crate::pr::policy_source::PolicySource::Overlay => "overlay".to_owned(),
                crate::pr::policy_source::PolicySource::Derived => "derived".to_owned(),
            },
        ),
        ("ancestry", ancestry.clone()),
        ("ancestry_base", ancestry_base.clone()),
        ("ancestry_merge_base", ancestry_merge_base.clone()),
    ]);
    for (name, value) in &pairs {
        hash_field(&mut hasher, name, value);
    }
    let snapshot_sha256 = sha256_hex(&hasher.finalize());

    let generation_seconds = inputs.generation_seconds.max(0);
    let lifetime = receipt_lifetime_seconds(generation_seconds);
    let policy_source = match inputs.policy.source {
        crate::pr::policy_source::PolicySource::Overlay => "overlay".to_owned(),
        crate::pr::policy_source::PolicySource::Derived => "derived".to_owned(),
    };

    MergeReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        pr: inputs.pr,
        issued_at_unix: inputs.now_unix,
        expires_at_unix: inputs.now_unix.saturating_add(lifetime),
        generation_seconds,
        snapshot_sha256,
        operation,
        repository,
        author_policy,
        author_policy_source,
        base_ref_name: inputs.view.base_ref_name.clone(),
        base_ref_oid: inputs.view.base_ref_oid.clone(),
        head_ref_name: inputs.view.head_ref_name.clone(),
        head_ref_oid: inputs.view.head_ref_oid.clone(),
        head_repository: inputs
            .view
            .head_repository
            .as_ref()
            .map(|repo| repo.name_with_owner.clone()),
        state: inputs.view.state.clone(),
        is_draft: inputs.view.is_draft,
        labels,
        mergeable: inputs.merge_state.mergeable.clone(),
        merge_state_status: inputs.merge_state.status.clone(),
        auto_merge: inputs.merge_state.auto_merge,
        review_decision: inputs.view.review_decision.clone(),
        checks_sha256,
        conversations_sha256,
        findings_sha256,
        policy_identity,
        policy_revision,
        policy_source,
        ancestry,
        ancestry_base_commit: ancestry_base,
        ancestry_merge_base,
    }
}

/// The repository the decision targets, as the PR's own URL names it.
///
/// `-` when the payload carried no URL: the value is bound so a receipt from
/// another repository cannot describe this decision, and an absent one is
/// recorded rather than guessed.
fn repository_of(inputs: &SnapshotInputs<'_>) -> String {
    inputs
        .view
        .url
        .as_deref()
        .and_then(repository_from_url)
        .unwrap_or_else(|| "-".to_owned())
}

/// `owner/repo` from a pull-request URL, ignoring the host and any suffix.
fn repository_from_url(url: &str) -> Option<String> {
    let path = url.split_once("://").map_or(url, |(_, rest)| rest);
    let mut segments = path.split('/');
    segments.next()?;
    let owner = segments.next()?;
    let repo = segments.next()?;
    let rest = segments.next()?;
    (!owner.is_empty() && !repo.is_empty() && rest.starts_with("pull"))
        .then(|| format!("{owner}/{repo}"))
}

/// Why a supplied receipt does not authorize the current snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptVerdict {
    /// The receipt matches the recomputed snapshot and is still fresh.
    Fresh,
    /// The receipt expired.
    Expired,
    /// The snapshot changed since the receipt was issued.
    Changed,
    /// The effective policy moved: the rule, its authority, or the required
    /// content is not the one the receipt was issued under.
    PolicyChanged(String),
    /// The receipt is malformed or belongs to another PR or operation.
    Invalid(String),
}

/// Validates a previously issued receipt against a freshly computed one.
///
/// The order puts the decision's identity before its freshness: a receipt
/// issued under a different policy or for a different operation is not
/// "stale", it is evidence for another decision, and reporting it as merely
/// expired would invite waiting for the clock instead of obtaining a new
/// approval.
#[must_use]
pub fn validate_receipt(
    supplied: &MergeReceipt,
    refreshed: &MergeReceipt,
    now_unix: i64,
) -> ReceiptVerdict {
    if supplied.schema_version != RECEIPT_SCHEMA_VERSION {
        return ReceiptVerdict::Invalid(format!(
            "receipt schema_version is {} (expected {RECEIPT_SCHEMA_VERSION})",
            supplied.schema_version
        ));
    }
    if supplied.pr != refreshed.pr {
        return ReceiptVerdict::Invalid(format!(
            "receipt is for PR {} but the requested PR is {}",
            supplied.pr, refreshed.pr
        ));
    }
    if supplied.operation != refreshed.operation {
        return ReceiptVerdict::Invalid(format!(
            "receipt authorizes '{}' but this write is '{}'",
            supplied.operation, refreshed.operation
        ));
    }
    if supplied.repository != refreshed.repository {
        return ReceiptVerdict::Invalid(format!(
            "receipt is for repository '{}' but this write targets '{}'",
            supplied.repository, refreshed.repository
        ));
    }
    let lifetime = supplied
        .expires_at_unix
        .saturating_sub(supplied.issued_at_unix);
    if !(RECEIPT_LIFETIME_SECONDS..=MAX_RECEIPT_LIFETIME_SECONDS).contains(&lifetime) {
        return ReceiptVerdict::Invalid(format!(
            "receipt lifetime is {lifetime}s (expected {RECEIPT_LIFETIME_SECONDS}..={MAX_RECEIPT_LIFETIME_SECONDS} seconds)"
        ));
    }
    // The recorded generation is what bounds the window, so it must agree with
    // the sealed lifetime: a hand-edited expiry cannot claim a long collection
    // it did not pay for.
    let expected_lifetime = receipt_lifetime_seconds(supplied.generation_seconds);
    if lifetime != expected_lifetime {
        return ReceiptVerdict::Invalid(format!(
            "receipt lifetime is {lifetime}s but {generation}s of collection yields {expected_lifetime}s",
            generation = supplied.generation_seconds
        ));
    }
    if supplied.issued_at_unix > now_unix.saturating_add(RECEIPT_LIFETIME_SECONDS) {
        return ReceiptVerdict::Invalid("receipt was issued in the future".to_owned());
    }
    if supplied.author_policy != refreshed.author_policy
        || supplied.author_policy_source != refreshed.author_policy_source
    {
        return ReceiptVerdict::PolicyChanged(format!(
            "author eligibility is '{} ({})' now, the receipt was issued under '{} ({})'",
            refreshed.author_policy,
            refreshed.author_policy_source,
            supplied.author_policy,
            supplied.author_policy_source
        ));
    }
    if supplied.policy_identity != refreshed.policy_identity {
        return ReceiptVerdict::PolicyChanged(format!(
            "the required policy is {} now, the receipt was issued under {}",
            short(&refreshed.policy_identity),
            short(&supplied.policy_identity)
        ));
    }
    if now_unix > supplied.expires_at_unix {
        return ReceiptVerdict::Expired;
    }
    if supplied.snapshot_sha256 != refreshed.snapshot_sha256 {
        return ReceiptVerdict::Changed;
    }
    ReceiptVerdict::Fresh
}

/// A digest rendered for a message, with its length stated once.
fn short(digest: &str) -> String {
    if digest == "absent" || digest.is_empty() {
        "no policy content".to_owned()
    } else {
        format!("'{}'", &digest[..digest.len().min(16)])
    }
}

/// Authorization for a snapshot that never stabilized.
#[must_use]
pub fn unstable(message: String) -> Authorization {
    Authorization {
        schema_version: RECEIPT_SCHEMA_VERSION,
        decision: AuthorizationDecision::Unknown,
        reasons: vec![AuthorizationReason::new(codes::SNAPSHOT_MOVED, message)],
        receipt: None,
    }
}

/// Current UTC epoch seconds.
#[must_use]
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |delta| {
            i64::try_from(delta.as_secs()).unwrap_or(i64::MAX)
        })
}

/// Applies a caller-supplied receipt to a freshly computed authorization.
///
/// The refreshed authorization is never upgraded: a receipt can only turn
/// `MERGE_ALLOWED` into `UNKNOWN` (expired, changed, malformed, or issued under
/// a different policy), never the other way round. Every refusal names the
/// validation that resolves it, so the operator is never left to infer whether
/// the answer is "wait" or "obtain a fresh approval".
#[must_use]
pub fn apply_expected_receipt(
    refreshed: Authorization,
    document: &str,
    now_unix: i64,
) -> Authorization {
    let supplied = match extract_receipt(document) {
        Ok(receipt) => receipt,
        Err(message) => return refuse(codes::RECEIPT_INVALID, message, None),
    };

    // A refresh that is not allowed already carries its own reasons; adding a
    // receipt verdict would bury the real cause.
    let Some(refreshed_receipt) = refreshed.receipt.clone() else {
        return refreshed;
    };
    let step = refresh_step(supplied.pr);

    match validate_receipt(&supplied, &refreshed_receipt, now_unix) {
        ReceiptVerdict::Fresh => refreshed,
        ReceiptVerdict::Expired => refuse(
            codes::RECEIPT_EXPIRED,
            format!(
                "receipt expired at unix {expires} (now {now_unix}); issued at {issued} after {generation}s of collection",
                expires = supplied.expires_at_unix,
                issued = supplied.issued_at_unix,
                generation = supplied.generation_seconds,
            ),
            Some(step),
        ),
        ReceiptVerdict::Changed => refuse(
            codes::RECEIPT_CHANGED,
            "the snapshot changed since the receipt was issued".to_owned(),
            Some(step),
        ),
        ReceiptVerdict::PolicyChanged(detail) => refuse(
            codes::RECEIPT_POLICY_CHANGED,
            format!("the decision's policy changed: {detail}"),
            Some(step),
        ),
        ReceiptVerdict::Invalid(message) => refuse(codes::RECEIPT_INVALID, message, Some(step)),
    }
}

/// An `UNKNOWN` authorization carrying one refusal reason.
fn refuse(code: &str, message: String, next_step: Option<String>) -> Authorization {
    let mut reason = AuthorizationReason::new(code, message);
    reason.next_step = next_step;
    Authorization {
        schema_version: RECEIPT_SCHEMA_VERSION,
        decision: AuthorizationDecision::Unknown,
        reasons: vec![reason],
        receipt: None,
    }
}

/// Extracts the receipt from a full `pr ready --format json` document.
///
/// A standalone receipt document is deliberately rejected: the file has to be
/// the complete report the tool produced, so a hand-written token cannot pass.
///
/// # Errors
///
/// Returns an error when the document is not a readiness report carrying an
/// authorizing receipt.
pub fn extract_receipt(document: &str) -> std::result::Result<MergeReceipt, String> {
    let report: ReadinessReport =
        serde_json::from_str(document).map_err(|err| format!("not a readiness report: {err}"))?;
    let authorization = report.authorization;
    if authorization.decision != AuthorizationDecision::MergeAllowed {
        return Err(format!(
            "report authorization is {}, not MERGE_ALLOWED",
            authorization.decision.as_str()
        ));
    }
    authorization
        .receipt
        .ok_or_else(|| "MERGE_ALLOWED report carried no receipt".to_owned())
}

#[cfg(test)]
#[path = "receipt_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "receipt_digest_tests.rs"]
mod digest_tests;
