//! Who a sweep is allowed to merge (#519).
//!
//! Merging was restricted to own/bot/admin-authored pull requests with no way to
//! relax that. It is now a declared policy with the safe value as the compiled-in
//! default:
//!
//! * [`AuthorPolicy::Owned`] — only an author `classify_author` calls
//!   [`Owner::Owned`]. This is today's behaviour and the default.
//! * [`AuthorPolicy::OwnedOrExternalGreen`] — an *external* author's pull
//!   request may merge, but only when the authorization snapshot carries zero
//!   blockers. "Green" is not a separate judgement here: it is exactly the
//!   readiness verdict, so whatever gates an owned merge gates an external one,
//!   including the required-check rules from #515/#516 and the conversation
//!   dispositions from #517.
//!
//! # What the relaxed policy does not relax
//!
//! The extra permission is one-way and minimal: an external branch is read and
//! merged, never written. No `update-branch`, no comment, no push, no thread
//! resolution, no closure — under either policy. A blocker on an external
//! pull request is still `skipped: external` with the findings reported, because
//! the tool cannot fix a branch it does not own.
//!
//! Draft and `hold`/`wip`/`do-not-merge` remain hard stops for every author: they
//! are the author's own decisions, and relaxing who may merge is not a licence to
//! override them.

use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::pr::sweep::step::Owner;

/// The configuration file the `[pr]` table lives in.
pub const CONFIG_FILE: &str = "do-harness.toml";

/// The `[pr]` table of `do-harness.toml`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PrConfig {
    /// Who a `pr sweep` may merge. Absent means [`AuthorPolicy::Owned`].
    ///
    /// Typed rather than a string so a misspelling is a configuration error at
    /// load time instead of a silent fallback to the default: a policy that
    /// widens what automation may merge must never be *guessed*.
    #[serde(default)]
    pub author_policy: AuthorPolicy,
}

/// Who a sweep may merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum AuthorPolicy {
    /// Only own/bot/admin-authored pull requests (the default).
    #[default]
    #[value(name = "owned")]
    Owned,
    /// Also an external author's pull request, but only when it is fully green.
    #[value(name = "owned-or-external-green")]
    OwnedOrExternalGreen,
}

impl AuthorPolicy {
    /// The stable token recorded in the report.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owned => "owned",
            Self::OwnedOrExternalGreen => "owned-or-external-green",
        }
    }

    /// Whether a pull request by this author may be merged at all.
    ///
    /// [`Owner::UnknownIdentity`] is never mergeable: "we could not tell whose
    /// branch this is" is not evidence that it is safe to merge. The relaxed
    /// policy widens `External` only.
    #[must_use]
    pub fn may_merge(self, owner: Owner) -> bool {
        match (self, owner) {
            (_, Owner::Owned) | (Self::OwnedOrExternalGreen, Owner::External) => true,
            (Self::Owned, Owner::External) | (_, Owner::UnknownIdentity) => false,
        }
    }
}

/// Where the effective [`AuthorPolicy`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PolicySource {
    /// The `--author-policy` flag of this invocation.
    Flag,
    /// The `[pr] author_policy` key of `do-harness.toml`.
    Repository,
    /// The compiled-in default, because neither the flag nor the file set it.
    Default,
}

impl PolicySource {
    /// The stable token recorded in a report.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Flag => "flag",
            Self::Repository => "repository",
            Self::Default => "default",
        }
    }
}

/// The effective policy and the source that established it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    /// The policy every merge gate must apply.
    pub policy: AuthorPolicy,
    /// Which input established it, so a report can say *why* it wins.
    pub source: PolicySource,
}

/// The policy the requested [`AuthorPolicy`] resolves to, and its source.
///
/// Precedence is flag, then repository configuration, then the compiled-in
/// default, so an invocation can narrow or widen what the repository declared
/// without editing a file — and a repository can set the default once. This is
/// the one resolution: `pr sweep` executes it and `pr explain` reports it, so a
/// explanation cannot describe a rule the sweep does not apply.
///
/// # Errors
///
/// Returns an error when `do-harness.toml` exists but cannot be read or parsed;
/// a malformed value is never silently replaced by the default.
pub fn resolve_with_source(root: &Path, flag: Option<AuthorPolicy>) -> Result<Resolved> {
    if let Some(policy) = flag {
        return Ok(Resolved {
            policy,
            source: PolicySource::Flag,
        });
    }
    let config = crate::config::load_sync(root)?;
    let source = if declared_token(root).is_some() {
        PolicySource::Repository
    } else {
        PolicySource::Default
    };
    Ok(Resolved {
        policy: config.pr.author_policy,
        source,
    })
}

/// The declared policy, validated, or `None` when the file declares none.
///
/// Validation here never depends on a flag, so an explanation can report a
/// repository setting a flag would skip — the case a bare early return cannot
/// describe. Execution keeps the flag-first precedence from #519, where a broken
/// file must not block a deliberately narrow invocation.
///
/// # Errors
///
/// As [`resolve_with_source`].
pub fn declared_policy(root: &Path) -> Result<Option<AuthorPolicy>> {
    if declared_token(root).is_none() {
        return Ok(None);
    }
    Ok(Some(crate::config::load_sync(root)?.pr.author_policy))
}

/// The `[pr] author_policy` token the configuration file declares, if any.
///
/// Read from the raw document because the typed load cannot distinguish
/// "declared as the default" from "absent", and a report that cannot tell those
/// apart would attribute a default to the repository. This only ever *names* a
/// value; [`declared_policy`] is what decides whether it is valid.
pub fn declared_token(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(CONFIG_FILE)).ok()?;
    let document: toml::Value = toml::from_str(&text).ok()?;
    document
        .get("pr")?
        .get("author_policy")?
        .as_str()
        .map(str::to_owned)
}

/// The policy the requested [`AuthorPolicy`] resolves to.
///
/// # Errors
///
/// As [`resolve_with_source`].
pub fn resolve(root: &Path, flag: Option<AuthorPolicy>) -> Result<AuthorPolicy> {
    Ok(resolve_with_source(root, flag)?.policy)
}

#[cfg(test)]
#[path = "author_policy_tests.rs"]
mod tests;
