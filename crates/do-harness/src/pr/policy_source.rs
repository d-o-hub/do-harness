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
use super::rules::MergeRules;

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
    /// The derived rules, when the derived source decided.
    pub rules: Option<MergeRules>,
    /// Required check contexts from the deciding source, or `None` when the
    /// source could not be read.
    ///
    /// This is what makes a non-required skip a *skip* rather than a failure.
    /// `None` is not "nothing is required" — it is "unknown", and the CI
    /// classifier refuses to wave a skip through on it.
    pub required: Option<Vec<String>>,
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
            rules: None,
            required: None,
            warnings: Vec::new(),
        }
    }
}

/// What the overlay decides with, read from one snapshot of the file.
struct OverlaySummary {
    required: Vec<String>,
    identity: String,
}

impl OverlaySummary {
    /// Hashes the typed policy, in a stable field order.
    ///
    /// Serializing the parsed value means comments, whitespace and key order in
    /// the file cannot move the digest, while every field the typed
    /// configuration accepts — required contexts with their pinned app ids
    /// included — does. `#[serde(deny_unknown_fields)]` on the type turns a
    /// misspelled key into a parse error instead of a silently wider policy,
    /// so this covers everything the overlay can require.
    fn from_text(text: &str) -> Option<Self> {
        let policy: policy::PrMergePolicy = toml::from_slice(text.as_bytes()).ok()?;
        let canonical = serde_json::to_string(&policy).ok()?;
        let identity = hex::encode(Sha256::digest(canonical.as_bytes()));
        Some(Self {
            required: policy
                .required_status_checks
                .required
                .iter()
                .map(|item| item.context.clone())
                .collect(),
            identity,
        })
    }
}

/// The required contexts and content digest the overlay declares, when it can
/// be read.
///
/// Separate from [`policy::evaluate`] because that function answers "does the
/// server still match this file", which is a different question from "which
/// contexts does this file require". A file that exists but cannot be parsed has
/// no answer, hence the `Option`.
fn overlay_summary(root: &Path) -> Option<OverlaySummary> {
    let text = std::fs::read_to_string(root.join(policy::POLICY_PATH)).ok()?;
    OverlaySummary::from_text(&text)
}

/// Decides from the overlay when it exists, and from the server otherwise.
///
/// # Errors
///
/// Never returns an error for a missing overlay: that is the adopting-repository
/// case. API failures are reported inside [`ResolvedPolicy`] as `known = false`
/// so the caller keeps its existing fail-closed verdict.
pub fn resolve(root: &Path, base: &str) -> ResolvedPolicy {
    if root.join(policy::POLICY_PATH).exists() {
        // Overlay present: today's behaviour, unchanged, drift gate included.
        return match policy::evaluate(root) {
            Ok(report) => {
                // The overlay's own required list is the decision when it has
                // one; a drift/unknown decision means the file and the server
                // disagree, so the required set is not established either.
                let known = report.decision != PolicyDecision::Unknown;
                let summary = if known {
                    overlay_summary(root).unwrap_or_else(|| OverlaySummary {
                        required: Vec::new(),
                        identity: String::new(),
                    })
                } else {
                    OverlaySummary {
                        required: Vec::new(),
                        identity: String::new(),
                    }
                };
                ResolvedPolicy {
                    source: PolicySource::Overlay,
                    known,
                    ok: report.decision == PolicyDecision::Pass,
                    revision: report.policy_sha256,
                    identity: known.then_some(summary.identity),
                    rules: None,
                    required: known.then_some(summary.required),
                    warnings: Vec::new(),
                }
            }
            Err(err) => {
                // Carry the reason instead of dropping it: an overlay that
                // exists but cannot be evaluated is `policy_unavailable`, and a
                // report that says only "unavailable" leaves the reader with no
                // way to tell a permission problem from a malformed file.
                let mut resolved = ResolvedPolicy::unavailable();
                resolved
                    .warnings
                    .push(format!("the merge policy could not be evaluated: {err:#}"));
                resolved
            }
        };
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
                required: Some(rules.required.iter().map(|c| c.context.clone()).collect()),
                rules: Some(rules),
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
