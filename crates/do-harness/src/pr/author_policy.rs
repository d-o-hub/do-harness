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
/// a malformed value is never silently replaced by the default. An explicit flag
/// returns before the file is read, so a broken declaration cannot block a
/// deliberately narrow invocation (#519); [`declaration`] is what a diagnostic
/// calls when it must validate the file anyway.
pub fn resolve_with_source(root: &Path, flag: Option<AuthorPolicy>) -> Result<Resolved> {
    if let Some(policy) = flag {
        return Ok(Resolved::from_flag(policy));
    }
    Ok(declaration(root)?.resolved(flag))
}

impl Resolved {
    /// The policy an explicit `--author-policy` establishes (#519).
    #[must_use]
    pub fn from_flag(policy: AuthorPolicy) -> Self {
        Self {
            policy,
            source: PolicySource::Flag,
        }
    }
}

/// What the `[pr]` table declares, typed, from one snapshot of the file.
///
/// The repository declaration and its effective value are one value because a
/// report that read them separately could describe a file that changed between
/// the two reads — and the declared token alone cannot distinguish "the file
/// declares the default" from "the file declares nothing", which is exactly the
/// difference a default attribution must not get wrong.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Declaration {
    /// The policy the typed configuration resolves from the file's bytes.
    pub policy: AuthorPolicy,
    /// Whether the file names `[pr] author_policy` at all.
    pub declared: bool,
}

impl Declaration {
    /// The effective policy and the source that established it.
    ///
    /// Precedence is the flag, then the `[pr] author_policy` the file declares,
    /// then the compiled-in default (#519). The one match lives here so a report
    /// and the sweep cannot disagree about which input wins;
    /// [`resolve_with_source`] returns a flag before the file is read, and this
    /// function is what decides every case that has to look at the declaration.
    #[must_use]
    pub fn resolved(self, flag: Option<AuthorPolicy>) -> Resolved {
        let Some(policy) = flag else {
            let source = if self.declared {
                PolicySource::Repository
            } else {
                PolicySource::Default
            };
            return Resolved {
                policy: self.policy,
                source,
            };
        };
        Resolved::from_flag(policy)
    }
}

/// Reads the `[pr]` table exactly once and reports what it declares.
///
/// A malformed file is an error here whatever a flag would decide, because an
/// explanation of the repository's rule must not report "not declared" for a
/// file it could not parse: a `#[serde(deny_unknown_fields)]` typo, a
/// non-string value and a reading failure are all facts about the repository,
/// not absences.
///
/// # Errors
///
/// Returns an error when `do-harness.toml` exists but cannot be read or parsed.
pub fn declaration(root: &Path) -> Result<Declaration> {
    let Some(text) = crate::config::read_sync(root)? else {
        return Ok(Declaration::default());
    };
    let policy = crate::config::parse_sync(root, &text)?.pr.author_policy;
    Ok(Declaration {
        policy,
        declared: raw_token(&text).is_some(),
    })
}

/// The `[pr] author_policy` token the file literally holds, for diagnostics only.
///
/// A reading failure, a parse failure or a non-string value yields `None`, so
/// this can never establish that a repository declares nothing: [`declaration`]
/// decides that, and fails closed. This only ever *names* the tokens a
/// diagnostic quotes back at the operator.
pub fn declared_token(root: &Path) -> Option<String> {
    raw_token(&std::fs::read_to_string(root.join(CONFIG_FILE)).ok()?)
}

/// The `[pr] author_policy` string in configuration text, if it holds one.
fn raw_token(text: &str) -> Option<String> {
    let document: toml::Value = toml::from_str(text).ok()?;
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
