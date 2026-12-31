//! Which merge policy decides, and what it says.
//!
//! Two sources can decide readiness:
//!
//! * `plans/pr-merge-policy.toml` — the strict overlay this repository pins its
//!   own ruleset id in. When it exists, it decides exactly as it always has,
//!   including the drift gate.
//! * the server, via [`super::rules::MergeRules`] — the fallback an adopting
//!   repository gets, because it has no overlay and never will.
//!
//! The order is the whole design: an overlay is an explicit tightening, so its
//! presence must never be silently superseded. Absence is not an error, which
//! is what fixes the permanently-`UNKNOWN` merge authorization in any
//! repository without the file.

use std::path::Path;

use sha2::{Digest, Sha256};

use super::policy::POLICY_ABSENT_HINT;
use super::policy::{self, PolicyDecision};
use super::rules::{MergeRules, RequiredContext};

/// Which source produced the decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicySource {
    /// `plans/pr-merge-policy.toml` decided.
    Overlay,
    /// The server-derived rules decided.
    Derived,
}

/// The resolution of the merge policy for one pull request.
#[derive(Debug, Clone)]
pub struct ResolvedPolicy {
    /// Which source decided.
    pub source: PolicySource,
    /// Whether a policy decision could be reached at all.
    pub known: bool,
    /// Whether that decision permits merging.
    pub ok: bool,
    /// Raw revision reported alongside the decision: the overlay file's
    /// sha256, or the derived rules' digest.
    ///
    /// This identifies *bytes*, so it is reported and never bound: a comment
    /// added to `plans/pr-merge-policy.toml` would move it while the policy
    /// decides exactly as before. [`Self::identity`] is the value a receipt
    /// binds.
    pub revision: Option<String>,
    /// Digest of the required policy content that decided, or `None` when no
    /// decision could be reached.
    ///
    /// Computed from the typed decision inputs rather than the file, so a
    /// change to a required include or a pinned enforcement app invalidates a
    /// previously issued receipt while an advisory edit — a comment, a skill, a
    /// document — leaves it valid (#880). It identifies policy content and can
    /// never grant authority.
    pub identity: Option<String>,
    /// Minimum number of approvals enforced by the host.
    pub approvals: u64,
    /// Required check contexts from the deciding source, or `None` when the
    /// source could not be read.
    ///
    /// This is what makes a non-required skip a *skip* rather than a failure.
    /// `None` is not "nothing is required" — it is "unknown", and the CI
    /// classifier refuses to wave a skip through on it.
    pub required: Option<Vec<RequiredContext>>,
    /// Non-fatal observations worth surfacing (for example a ruleset that
    /// requires no checks at all).
    pub warnings: Vec<String>,
}

impl ResolvedPolicy {
    fn unavailable() -> Self {
        Self {
            source: PolicySource::Derived,
            known: false,
            ok: false,
            revision: None,
            identity: None,
            approvals: 0,
            required: None,
            warnings: Vec::new(),
        }
    }
}

fn resolve_overlay(root: &Path, base: &str, bytes: &[u8]) -> anyhow::Result<ResolvedPolicy> {
    let declaration: policy::PrMergePolicy = toml::from_slice(bytes)?;
    let revision = hex::encode(Sha256::digest(bytes));
    let report = policy::evaluate_snapshot(root, &declaration, revision, base)?;
    let known = report.decision != PolicyDecision::Unknown;
    let identity = hex::encode(Sha256::digest(serde_json::to_vec(&declaration)?));
    let review = &declaration.pull_request;
    let specific = review.require_code_owner_review
        || review.require_last_push_approval
        || review.require_extra_approval_for_unattributed_changes;
    let required = declaration
        .required_status_checks
        .required
        .into_iter()
        .map(|item| {
            Ok(RequiredContext {
                context: item.context,
                integration_id: item.integration_id.map(u64::try_from).transpose()?,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let warnings = report
        .findings
        .iter()
        .map(|finding| {
            format!(
                "{}: {} expects {}, server reports {}. {}",
                policy::POLICY_PATH,
                finding.field,
                finding.expected,
                finding.actual,
                finding.remediation
            )
        })
        .collect();
    Ok(ResolvedPolicy {
        source: PolicySource::Overlay,
        known,
        ok: report.decision == PolicyDecision::Pass,
        revision: report.policy_sha256,
        identity: known.then_some(identity),
        approvals: u64::from(review.required_approving_review_count).max(u64::from(specific)),
        required: known.then_some(required),
        warnings,
    })
}

/// Decides from the overlay when it exists, and from the server otherwise.
///
/// # Errors
///
/// Never returns an error for a missing overlay: that is the adopting-repository
/// case. API failures are reported inside [`ResolvedPolicy`] as `known = false`
/// so the caller keeps its existing fail-closed verdict.
pub fn resolve(root: &Path, base: &str) -> ResolvedPolicy {
    let overlay = match std::fs::read(root.join(policy::POLICY_PATH)) {
        Ok(bytes) => Some(resolve_overlay(root, base, &bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => Some(Err(err.into())),
    };
    if let Some(result) = overlay {
        return result.unwrap_or_else(|err| ResolvedPolicy {
            source: PolicySource::Overlay,
            warnings: vec![format!("cannot evaluate {}: {err:#}", policy::POLICY_PATH)],
            ..ResolvedPolicy::unavailable()
        });
    }

    match MergeRules::load(root, base) {
        Ok(rules) => {
            let mut warnings = Vec::new();
            if rules.has_no_required_checks() {
                warnings.push(format!(
                    "the server ruleset for '{base}' requires no status checks; \
                     an empty required set is not proof that verification ran \
                     ({POLICY_ABSENT_HINT})"
                ));
            }
            ResolvedPolicy {
                source: PolicySource::Derived,
                // A contradiction between the ruleset and the repository's own
                // settings is a known blocker, not an unknown: the server said
                // something unambiguous and it cannot be honoured.
                known: true,
                ok: !rules.merge_method_unavailable(),
                revision: Some(rules.digest.clone()),
                identity: Some(rules.digest.clone()),
                required: Some(rules.required),
                approvals: rules
                    .approvals
                    .max(u64::from(rules.review_constraints.requires_approval())),
                warnings,
            }
        }
        Err(err) => {
            let mut resolved = ResolvedPolicy::unavailable();
            resolved
                .warnings
                .push(format!("the server ruleset could not be read: {err:#}"));
            resolved
        }
    }
}
