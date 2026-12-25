//! PR subcommand action definitions.

use std::path::PathBuf;

use clap::{Subcommand, ValueHint};

use crate::report::Format;

/// Available deterministic PR analysis actions.
#[derive(Debug, Subcommand)]
pub enum PrAction {
    /// Report the prospective merge impact of a PR or revision range.
    NoEffect {
        /// Pull request number; resolves base and head through `gh`.
        #[arg(value_name = "PR", conflicts_with_all = ["base", "head"])]
        pr: Option<u64>,
        /// Base revision (local mode; requires --head).
        #[arg(long, value_name = "REV", requires = "head")]
        base: Option<String>,
        /// Head revision (local mode; requires --base).
        #[arg(long, value_name = "REV", requires = "base")]
        head: Option<String>,
        /// Do not fetch the commits the proof needs.
        ///
        /// In a shallow or fresh clone the base and head objects are often
        /// absent, so the verdict is `UNKNOWN`. The default prefetches exactly
        /// those two refs under `refs/remotes/pr-triage/*`; this flag keeps the
        /// clone untouched and reproduces the pre-prefetch behaviour.
        #[arg(long)]
        no_fetch: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Emit the semantic residual: changed units evidence could not prove.
    Review {
        /// Pull request number; resolves base and head through `gh`.
        #[arg(value_name = "PR", conflicts_with_all = ["base", "head"])]
        pr: Option<u64>,
        /// Base revision (local mode; requires --head).
        #[arg(long, value_name = "REV", requires = "head")]
        base: Option<String>,
        /// Head revision (local mode; requires --base).
        #[arg(long, value_name = "REV", requires = "base")]
        head: Option<String>,
        /// Ignore the cached report and recompute from scratch.
        #[arg(long)]
        recompute: bool,
        /// Review payload view.
        #[arg(long, value_enum, default_value_t = crate::pr::ReviewView::Audit)]
        view: crate::pr::ReviewView,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Check whether a pull request is ready to merge: merge state, CI checks, and review conversations.
    #[command(visible_alias = "readiness", visible_alias = "check")]
    Ready {
        /// Pull request number.
        #[arg(value_name = "PR")]
        pr: u64,
        /// Re-validate a previously issued authorization receipt (the full
        /// `pr ready --format json` report file). The snapshot is recomputed.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        expected_receipt: Option<PathBuf>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Approve the held workflow runs of a release pull request; anything
    /// outside the release policy (branch, workflow, actor) is listed and
    /// left for human review.
    ///
    /// Exit codes: 0 when every eligible run was approved (or none were
    /// held), 1 when an eligible run could not be approved, and 2 when the
    /// branch or repository cannot be resolved.
    ApproveRuns {
        /// Release branch to approve (must match `release/*`).
        #[arg(long, value_name = "BRANCH")]
        branch: String,
        /// List the runs that would be approved without approving anything.
        #[arg(long)]
        dry_run: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Classify a pull request's CI checks and commit statuses; fail closed on unknown.
    Checks {
        /// Pull request number.
        #[arg(value_name = "PR")]
        pr: u64,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Classify patch-coverage residue: waivable classes and lines needing tests.
    Waivers {
        /// Pull request number; resolves base and head through `gh`.
        #[arg(value_name = "PR", conflicts_with_all = ["base", "head", "patch"])]
        pr: Option<u64>,
        /// Base revision (local mode; requires --head).
        #[arg(long, value_name = "REV", requires = "head", conflicts_with = "patch")]
        base: Option<String>,
        /// Head revision (local mode; requires --base).
        #[arg(long, value_name = "REV", requires = "base", conflicts_with = "patch")]
        head: Option<String>,
        /// Patch file (unified diff) instead of a revision range.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "PATH")]
        patch: Option<PathBuf>,
        /// Measured lcov report to classify.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "PATH")]
        lcov: PathBuf,
        /// Previous lcov report: also report the changed lines covered since.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "PATH")]
        since: Option<PathBuf>,
        /// Prefix stripped from `SF:` paths (a CI checkout path).
        #[arg(long, value_name = "PREFIX")]
        strip_prefix: Option<String>,
        /// Output format; `text` prints the paste-ready review comment.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Record a structured disposition for a review, thread, comment, or finding.
    Disposition {
        /// Pull request number.
        #[arg(value_name = "PR")]
        pr: u64,
        /// Item reference (e.g. `issue-comment:123`, `review-thread:PRRT_...`, `review:PRR_...`, `finding:...`).
        #[arg(value_name = "ITEM_REF")]
        item_ref: String,
        /// Decision for the item (fixed, non-actionable, or waived).
        #[arg(long, value_enum)]
        decision: crate::pr::conversations::DispositionDecision,
        /// Full head commit SHA to bind the disposition to.
        #[arg(long)]
        head: String,
        /// Concrete rationale for the decision.
        #[arg(long)]
        reason: String,
        /// Optional evidence SHA (required if decision is fixed).
        #[arg(long)]
        evidence: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Collect and classify findings (annotations, code scanning, artifacts) and track issues.
    Findings {
        /// Pull request number.
        #[arg(value_name = "PR")]
        pr: u64,
        /// Issue creation mode: `plan` (preview only) or `create`.
        #[arg(long, value_enum, default_value_t = crate::pr::findings::IssuesMode::Plan)]
        issues: crate::pr::findings::IssuesMode,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
    },
    /// Orchestrate a deterministic, sequential PR sweep (read-only by default).
    Sweep {
        /// Sweep every open pull request.
        #[arg(long, conflicts_with = "pr")]
        all: bool,
        /// Sweep only this pull request number.
        #[arg(long, value_name = "PR")]
        pr: Option<u64>,
        /// Read-only inventory and report (the default).
        #[arg(long)]
        dry_run: bool,
        /// Authorize owned/bot branch updates and auto-merge disarm.
        #[arg(long)]
        execute: bool,
        /// Also authorize eligible merges and closures (requires --execute).
        #[arg(long, requires = "execute")]
        merge: bool,
        /// Wait bound (seconds) for CI and post-merge verification.
        #[arg(long, value_name = "SECONDS", default_value_t = 1200)]
        wait: u64,
        /// Who this sweep may merge: `owned` (default) or
        /// `owned-or-external-green`. Overrides `[pr] author_policy`.
        #[arg(long, value_name = "POLICY")]
        author_policy: Option<crate::pr::author_policy::AuthorPolicy>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Explain one operation's effective repository rule, read-only and without
    /// any `gh` call: `merge` currently resolves `author_policy` only.
    Explain {
        /// Who `pr sweep` may merge: `owned` (default) or
        /// `owned-or-external-green`. Overrides `[pr] author_policy`.
        #[arg(long, value_name = "POLICY")]
        author_policy: Option<crate::pr::author_policy::AuthorPolicy>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Update a pull request's branch to the latest base without overwriting
    /// author work (default is read-only; `--execute` acts only on an
    /// authorized own/known-bot head).
    UpdateBase {
        /// Pull request number.
        #[arg(value_name = "PR")]
        pr: u64,
        /// Execute the update (default is a read-only report).
        #[arg(long)]
        execute: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Direct PR number invocation (e.g. `do-harness pr 240`).
    #[command(external_subcommand)]
    External(Vec<String>),
}
