//! The write decision an evidence record belongs to (#880, #891).
//!
//! A readiness snapshot answers "may this pull request merge now". A receipt
//! adds the question a write boundary has to ask: *for which decision*? Two
//! inputs are not part of the pull request at all, so no field of the snapshot
//! catches them changing:
//!
//! * the **operation** — the write the evidence authorizes (`merge`);
//! * the **CLI author-eligibility rule** — `[pr] author_policy`, which decides
//!   *who* automation may merge, and which `pr sweep` applies at classify time
//!   from a declaration it read before its first `gh` call (#519).
//!
//! Keeping the rule out of the evidence was a real hole: tightening
//! `author_policy` from `owned-or-external-green` to `owned` between the
//! classification and the merge left a snapshot that was collected under the
//! wider rule looking fresh at the write. [`EvidenceScope`] is what a receipt
//! binds instead, and [`EvidenceScope::recheck`] is the re-read the write
//! boundary performs immediately before mutating anything.
//!
//! # What this is not
//!
//! The rule here is *CLI eligibility*, never approval authority. A host
//! approval — `reviewDecision`, a required review, branch protection — is the
//! provider's decision and is bound separately in the receipt
//! (`review_decision`, the conversation ledger, the required checks). The two
//! are recorded apart because neither can establish the other: a permissive
//! `author_policy` does not approve a pull request, and an approval on the host
//! does not extend what this tool may merge.

use std::path::Path;

use anyhow::Result;

use crate::pr::author_policy::{self, AuthorPolicy, PolicySource, Resolved};

/// The operation a merge decision authorizes.
///
/// Re-exported from `pr explain` rather than restated, so the operation an
/// explanation names and the operation a receipt binds cannot drift apart.
pub use crate::pr::explain::OPERATION as MERGE_OPERATION;

/// The operation, eligibility rule, and rule source one write is decided under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceScope {
    /// The write this evidence authorizes.
    pub operation: &'static str,
    /// Who automation may merge under.
    pub author_policy: AuthorPolicy,
    /// Which input established [`Self::author_policy`].
    pub author_policy_source: PolicySource,
}

impl EvidenceScope {
    /// The scope of a merge decided by the repository's own declaration.
    ///
    /// Resolution goes through [`author_policy::resolve_with_source`], the one
    /// function `pr sweep` executes and `pr explain` reports, so a receipt
    /// cannot name a rule the write path does not apply. Only a missing
    /// `do-harness.toml` selects the compiled-in default: a declaration that
    /// cannot be read is an error here, exactly as it is before inventory
    /// (#953).
    ///
    /// # Errors
    ///
    /// Returns an error when `do-harness.toml` exists but cannot be read or
    /// parsed.
    pub fn merge(root: &Path) -> Result<Self> {
        Ok(Self::from_resolved(
            MERGE_OPERATION,
            author_policy::resolve_with_source(root, None, None)?,
        ))
    }

    /// The scope of `operation` under an already resolved rule.
    #[must_use]
    pub fn from_resolved(operation: &'static str, resolved: Resolved) -> Self {
        Self {
            operation,
            author_policy: resolved.policy,
            author_policy_source: resolved.source,
        }
    }

    /// Re-reads the authoritative rule immediately before a write.
    ///
    /// This is the enforcement point for a policy that changed while a snapshot
    /// was being collected. An explicit `--author-policy` flag is re-applied
    /// rather than re-resolved from the file, which preserves #519's deliberate
    /// override contract: a flag states what *this invocation* may do, so the
    /// repository declaration is not consulted at all under it.
    ///
    /// # Errors
    ///
    /// Returns an error when the declaration now exists but cannot be read or
    /// parsed, or when it declares a value the typed configuration rejects.
    pub fn recheck(self, root: &Path, config: Option<&Path>) -> Result<Self> {
        let flag = match self.author_policy_source {
            PolicySource::Flag => Some(self.author_policy),
            PolicySource::Repository | PolicySource::Default => None,
        };
        Ok(Self::from_resolved(
            self.operation,
            author_policy::resolve_with_source(root, config, flag)?,
        ))
    }

    /// A stable one-line description, naming the authority with the rule.
    #[must_use]
    pub fn describe(self) -> String {
        format!(
            "{} ({})",
            self.author_policy.as_str(),
            self.author_policy_source.as_str()
        )
    }
}

#[cfg(test)]
#[path = "scope_tests.rs"]
mod tests;
