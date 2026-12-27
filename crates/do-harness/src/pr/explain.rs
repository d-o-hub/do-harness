//! `pr explain`: one operation's effective repository rule, read-only (#891).
//!
//! A shared workflow can allow a write while the adopting repository requires
//! maintainer approval, and a role name in a skill cannot establish who may
//! merge. The pilot here is deliberately narrow: explain how `author_policy`
//! resolves for `pr sweep` — the declared value, the compiled-in default, the
//! CLI override, the effective value, and the source that established it.
//!
//! Three properties make the explanation trustworthy:
//!
//! * it resolves through [`author_policy::declaration`] and
//!   [`author_policy::Resolved::from_flag`], the two typed pieces
//!   [`author_policy::resolve_with_source`] composes for `pr sweep`, so the
//!   report cannot describe a rule the sweep does not apply. It reads the file
//!   once and resolves from that snapshot, because a declaration read twice is
//!   not one declaration;
//! * it is read-only and offline — it never calls `gh`, never enters sweep
//!   inventory, and never creates the sweep state directory, so a dry run
//!   explains without side effects;
//! * a declaration it cannot read or parse is a configuration error naming the
//!   file, the key and the accepted values (exit 2), because a policy that
//!   widens what automation may merge must never be guessed — and that error is
//!   raised even when a valid `--author-policy` flag wins, since an early return
//!   cannot explain the repository setting it skipped.
//!
//! What the CLI verifies locally stops here: provider-enforced branch
//! protection and required approvals are the host's authority, and this command
//! says so rather than implying it proved them.

use std::path::Path;

use anyhow::{Result, anyhow};
use serde::Serialize;

use super::author_policy::{self, AuthorPolicy};
use crate::CliError;
use crate::report::Format;

/// The operation whose rule is explained.
pub const OPERATION: &str = "merge";

/// The rule this pilot explains.
pub const RULE: &str = "author_policy";

/// The compiled-in default, quoted so a report can name it without guessing.
pub const DEFAULT_POLICY: &str = "owned";

/// The `[pr] author_policy` tokens the typed configuration accepts.
const ACCEPTED: [&str; 2] = ["owned", "owned-or-external-green"];

/// One operation's effective rule, as text or JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Explanation {
    /// The operation the rule governs (`merge`).
    pub operation: &'static str,
    /// The rule itself (`author_policy`).
    pub rule: &'static str,
    /// The token `do-harness.toml` declares, when it declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared: Option<String>,
    /// The compiled-in default, which applies when nothing declares or overrides.
    pub default: &'static str,
    /// The `--author-policy` token of this invocation, when one was passed.
    #[serde(rename = "override", skip_serializing_if = "Option::is_none")]
    pub override_value: Option<String>,
    /// The value every merge gate will apply.
    pub effective: String,
    /// Which input established the effective value: `flag`, `repository`, or
    /// `default`.
    pub effective_source: &'static str,
    /// Where the CLI enforces the rule.
    pub enforcement: &'static str,
    /// What this command does not verify, stated rather than implied.
    pub provider_rules: &'static str,
}

/// Resolves the effective rule and records where each input came from.
///
/// # Errors
///
/// [`CliError::Usage`] when `do-harness.toml` cannot be parsed, or declares a
/// token the typed configuration does not accept; the message names the file,
/// the key and the accepted values.
pub fn explain(root: &Path, flag: Option<AuthorPolicy>) -> Result<Explanation, CliError> {
    let declaration = author_policy::declaration(root).map_err(|error| {
        let token = author_policy::declared_token(root);
        CliError::Usage(diagnose(root, error, token.as_deref()))
    })?;
    let resolved = declaration.resolved(flag);
    Ok(Explanation {
        operation: OPERATION,
        rule: RULE,
        declared: declaration
            .declared
            .then(|| declaration.policy.as_str().to_owned()),
        default: DEFAULT_POLICY,
        override_value: flag.map(|policy| policy.as_str().to_owned()),
        effective: resolved.policy.as_str().to_owned(),
        effective_source: resolved.source.as_str(),
        enforcement: "cli",
        provider_rules: "not evaluated: branch protection and required approvals are the host's authority",
    })
}

/// Turns a configuration failure into a diagnostic naming the offending key.
///
/// A token outside [`ACCEPTED`] is the case worth naming precisely: it is the
/// one an operator is most likely to hit, and "invalid value" alone would not
/// tell them which values the typed configuration takes.
fn diagnose(root: &Path, error: anyhow::Error, declared: Option<&str>) -> anyhow::Error {
    let Some(token) = declared else {
        return error;
    };
    if ACCEPTED.contains(&token) {
        return error;
    }
    let path = root.join(author_policy::CONFIG_FILE);
    anyhow::anyhow!(
        "invalid [pr] {RULE} in {}: '{token}' is not one of {}",
        path.display(),
        ACCEPTED.join(", ")
    )
}

/// Prints the explanation and reports nothing else.
///
/// # Errors
///
/// [`CliError::Usage`] as [`explain`], plus a serialization failure in JSON mode.
pub fn run(root: &Path, flag: Option<AuthorPolicy>, format: Format) -> Result<(), CliError> {
    let explanation = explain(root, flag)?;
    match format {
        Format::Json => {
            let body = crate::report::json_pretty(&explanation).map_err(|error| {
                CliError::Usage(anyhow!("cannot render the explanation: {error}"))
            })?;
            crate::output::out(body);
            Ok(())
        }
        Format::Text => {
            crate::output::out(format!("{} ({}):", explanation.rule, explanation.operation));
            crate::output::out(format!(
                "  declared:  {}",
                cell(explanation.declared.as_deref(), "not declared")
            ));
            crate::output::out(format!("  default:   {}", explanation.default));
            crate::output::out(format!(
                "  override:  {}",
                cell(explanation.override_value.as_deref(), "not passed")
            ));
            crate::output::out(format!(
                "  effective: {} ({})",
                explanation.effective, explanation.effective_source
            ));
            crate::output::out(format!("  scope:     {}", explanation.provider_rules));
            Ok(())
        }
    }
}

/// A report cell: the value, or the reason it is absent.
fn cell<'a>(value: Option<&'a str>, absent: &'a str) -> &'a str {
    value.unwrap_or(absent)
}

#[cfg(test)]
#[path = "explain_tests.rs"]
mod explain_tests;
