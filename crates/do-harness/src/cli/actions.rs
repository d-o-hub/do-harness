//! Subcommand action enums for `do-harness task`, `errors`, `trace`, and `hook`.
//!
//! Split from `cli.rs` to keep that file under the modularity cap.

use std::path::PathBuf;

use clap::{ArgAction, Args, Subcommand, ValueHint};

use crate::report::Format;

pub use super::skills_action::SkillsAction;
pub use super::trace_action::TraceAction;
/// Arguments for `do-harness cleanup`.
#[derive(Debug, Args)]
#[allow(clippy::struct_excessive_bools)]
pub struct CleanupArgs {
    /// Checkout pass: reclaim provably-landed worktree checkouts instead of
    /// build output (dry run by default; `--apply` acts on landed work).
    #[arg(long)]
    pub worktrees: bool,
    /// Checkout pass: reclaim checkout directories of this repository that the
    /// worktree registry no longer lists (dry run by default; `--apply` acts).
    #[arg(long)]
    pub orphans: bool,
    /// `--orphans` only: extra directory to scan for orphaned checkouts
    /// (repeatable).
    #[arg(
        long = "scan-root",
        value_name = "PATH",
        value_hint = ValueHint::DirPath,
        action = clap::ArgAction::Append
    )]
    pub scan_root: Vec<PathBuf>,
    /// `--orphans` only: directory that receives each removed checkout's
    /// rescue pack.
    #[arg(long, value_name = "PATH", value_hint = ValueHint::DirPath)]
    pub rescue: Option<PathBuf>,
    /// Checkout passes only: act on the reported verdicts.
    #[arg(long)]
    pub apply: bool,
    /// Checkout passes only: also drop the checkouts of clean, local-only
    /// branches, keeping every branch ref.
    #[arg(long)]
    pub unmerged_checkouts: bool,
    /// `--worktrees` only: comparison ref for the landed-work evidence
    /// (default `origin/main`).
    #[arg(long, value_name = "REF", requires = "worktrees")]
    pub base: Option<String>,
    /// Build cleanup only: retain the N most recently used eligible build
    /// trees.
    #[arg(long, value_name = "N")]
    pub keep: Option<usize>,
    /// Build cleanup only: restrict to this worktree (repeatable); default:
    /// every linked worktree.
    #[arg(
        long,
        value_name = "PATH",
        value_hint = ValueHint::DirPath,
        action = clap::ArgAction::Append
    )]
    pub worktree: Vec<PathBuf>,
    /// Build cleanup only: a redirected build tree to consider alongside
    /// `<worktree>/target`.
    #[arg(
        long,
        value_name = "PATH",
        value_hint = ValueHint::DirPath,
        action = clap::ArgAction::Append
    )]
    pub target_dir: Vec<PathBuf>,
    /// Build cleanup only: permit a build tree outside the worktree it belongs
    /// to.
    #[arg(long)]
    pub include_shared: bool,
    /// Build cleanup only: clean even when the merge proof is unavailable
    /// (documented risk).
    #[arg(long)]
    pub optimistic: bool,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
}

/// Available unattended-job actions.
#[derive(Debug, Subcommand)]
pub enum JobAction {
    /// Run an explicitly authorized unattended job from a spec.
    Run {
        /// Job spec (TOML) naming the task, revision, executor, and limits.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        spec: PathBuf,
        /// Continue an interrupted job with its remaining budget.
        #[arg(long)]
        resume: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Report durable job receipts without running anything.
    Status {
        /// Job id (default: every recorded job).
        #[arg(long, value_name = "ID")]
        id: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
}

#[path = "task_action.rs"]
mod task_action;
pub use task_action::{DepAction, TaskAction};

#[path = "pr_actions.rs"]
mod pr_actions;
pub use pr_actions::PrAction;

#[path = "design_review_action.rs"]
mod design_review_action;
pub use design_review_action::{DesignReviewAction, DesignReviewRunArgs, DispositionStatus};

/// Available `metrics` report scopes.
#[derive(Debug, Subcommand)]
pub enum MetricsAction {
    /// PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns.
    Pr {
        /// Repository as OWNER/NAME (any repository the caller can read).
        #[arg(long, value_name = "OWNER/NAME")]
        repo: String,
        /// Window: a duration (`30d`, `12h`, `2w`) or a date (`YYYY-MM-DD`).
        #[arg(long, value_name = "WINDOW", default_value = "30d")]
        since: String,
        /// Maximum pull requests measured, newest first.
        #[arg(long, value_name = "N", default_value_t = 30)]
        limit: usize,
        /// Ignore the cached snapshot and refetch.
        #[arg(long)]
        recompute: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Agent token usage: read one agent CLI's session counters read-only,
    /// print the report, and record a metrics event.
    Tokens {
        /// Which CLI's counters to read.
        #[arg(long, value_enum, default_value_t = crate::metrics::tokens::TokenSource::Opencode)]
        source: crate::metrics::tokens::TokenSource,
        /// Session store: the `OpenCode` database (default `$XDG_DATA_HOME/opencode/opencode.db`)
        /// or the `Vibe` session logs directory (default `$VIBE_HOME/logs/session`).
        #[arg(long, visible_alias = "db", value_name = "PATH", value_hint = clap::ValueHint::AnyPath)]
        store: Option<PathBuf>,
        /// Restrict to these session ids (repeatable). Explicit ids work across
        /// directories and bypass the limit; every one must exist, or the run
        /// fails naming the missing id and writes no event.
        #[arg(long = "session", value_name = "ID")]
        sessions: Vec<String>,
        /// Report every session in the directory, newest first.
        #[arg(long)]
        all: bool,
        /// Cap the number of sessions (default 1, or 20 with --all).
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
        /// Directory to scope the session selection to (default: the current
        /// directory). The scope is applied before the newest implicit session
        /// is chosen and before the limit, so another project's session is
        /// never attributed to this one.
        #[arg(long, value_name = "DIR", value_hint = clap::ValueHint::DirPath)]
        directory: Option<String>,
        /// Event file path (default: the dated events directory).
        #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
        out: Option<PathBuf>,
        /// Print the report only; write no event file.
        #[arg(long)]
        report: bool,
    },
}

/// Available error-signature actions.
#[derive(Debug, Subcommand)]
pub enum ErrorsAction {
    /// List fail-fast error signatures (prefixed with `sensor:`).
    List {
        /// Scope to one task id.
        #[arg(long, value_name = "ID")]
        task: Option<i64>,
        /// Filter by workstream scope (`branch:<name>`, `task:<id>`, `global`,
        /// or `all` for every workstream).
        #[arg(long, value_name = "SCOPE", conflicts_with = "task")]
        scope: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Clear fail-fast error signatures (`--sensor sensor:<name>`).
    Clear {
        /// Only clear this signature key (e.g. `sensor:<name>`).
        #[arg(long, value_name = "SENSOR")]
        sensor: Option<String>,
        /// Only clear signatures for this task id.
        #[arg(long, value_name = "ID")]
        task: Option<i64>,
        /// Only clear signatures for this workstream scope (`branch:<name>`,
        /// `task:<id>`, `global`, or `all` for every workstream).
        #[arg(long, value_name = "SCOPE", conflicts_with = "task")]
        scope: Option<String>,
        /// Allow clearing every workstream without a filter.
        #[arg(long)]
        force: bool,
        /// Perform dry run without clearing.
        #[arg(long)]
        dry_run: bool,
    },
}

/// Available hook-management actions.
#[derive(Debug, Copy, Clone, Subcommand)]
pub enum HookAction {
    /// Write pre-commit and pre-push hooks into `.git/hooks/`.
    Install {
        /// Overwrite foreign (unmanaged) hook files.
        #[arg(long)]
        force: bool,
    },
    /// Remove managed hooks, leaving foreign hook files untouched.
    Uninstall,
    /// Show whether the managed hooks and release binary are present.
    Status {
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Show diff between installed hooks and current templates.
    Diff,
    /// Refuse a commit on a protected branch (run by the pre-commit hook).
    Guard,
}

/// Available impact-gated feedback actions.
#[derive(Debug, Subcommand)]
pub enum FeedbackAction {
    /// Generate a local feedback draft from recurring or severe failure evidence.
    Draft {
        /// Target repository (`OWNER/REPO`).
        #[arg(long, value_name = "OWNER/REPO")]
        repo: String,
        /// Historical search window in days (default: 30).
        #[arg(long, value_name = "DAYS")]
        days: Option<i64>,
        /// Minimum independent attributable fires required (default: 3).
        #[arg(long, value_name = "N")]
        min_fires: Option<u32>,
        /// Write draft to specific file path.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Explicitly submit a feedback draft.
    Submit {
        /// Path to the prepared draft JSON file.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        draft: PathBuf,
        /// Target repository override.
        #[arg(long, value_name = "OWNER/REPO")]
        repo: Option<String>,
        /// Skip interactive confirmation (unattended mode).
        #[arg(long)]
        yes: bool,
        /// Perform search and preview without creating an issue.
        #[arg(long)]
        dry_run: bool,
    },
    /// Fully automated end-to-end feedback generation, deduplication, and submission.
    Auto {
        /// Target repository (`OWNER/REPO`).
        #[arg(long, value_name = "OWNER/REPO")]
        repo: String,
        /// Historical search window in days (default: 30).
        #[arg(long, value_name = "DAYS")]
        days: Option<i64>,
        /// Minimum independent attributable fires required (default: 3).
        #[arg(long, value_name = "N")]
        min_fires: Option<u32>,
        /// Perform candidate generation and deduplication search without publishing.
        #[arg(long)]
        dry_run: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// File a defect report against the tool's own repository.
    Report {
        /// Target repository override (default: the tool's own repository).
        #[arg(long, value_name = "OWNER/REPO")]
        repo: Option<String>,
        /// Failure message to report.
        #[arg(long, value_name = "TEXT")]
        error: String,
        /// Log file whose tail is attached to the report.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        log: Option<PathBuf>,
        /// Classify the report as a warning rather than an error.
        #[arg(long)]
        warning: bool,
        /// Skip interactive confirmation (unattended mode).
        #[arg(long)]
        yes: bool,
        /// Perform search and preview without creating an issue.
        #[arg(long)]
        dry_run: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
}

/// Available doctor actions.
#[derive(Debug, Subcommand)]
pub enum DoctorAction {
    /// Check repository PR merge policy against configured expectations.
    PrPolicy {
        /// Output format.
        #[arg(long, value_enum)]
        format: Option<Format>,
    },
}

/// Arguments for `do-harness loc`.
#[derive(Debug, Args)]
pub struct LocArgs {
    /// Scan directory, relative to workspace root (repeatable or comma-separated).
    #[arg(long = "dir", value_name = "DIR", action = ArgAction::Append)]
    pub dir: Vec<String>,
    /// Scan extension (repeatable or comma-separated, e.g. rs, ts, tsx).
    #[arg(long = "ext", value_name = "EXT", action = ArgAction::Append)]
    pub ext: Vec<String>,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
    /// Show only files at or above the 450-line decomposition threshold.
    #[arg(long)]
    pub warn: bool,
    /// Fail (exit 1) when any measured file exceeds the 500-line ceiling, or
    /// when the resolved scope matches no file at all. This is the gate the
    /// `loc` sensor runs; without it the command only reports.
    #[arg(long)]
    pub strict: bool,
    /// Glob for a file the ceiling does not gate (repeatable or
    /// comma-separated). Defaults to the conventional test paths (`tests/**`,
    /// `**/tests/**`, `**/*_test.*`, `**/*_tests.*`, `**/tests.*`); pass an
    /// empty value to gate every measured file.
    #[arg(long = "test-globs", value_name = "GLOB", action = ArgAction::Append)]
    pub test_globs: Vec<String>,
    /// Files or directories to measure (default: scan workspace roots).
    #[arg(value_hint = ValueHint::AnyPath, value_name = "PATH")]
    pub paths: Vec<PathBuf>,
}

/// Arguments for `do-harness split`.
#[derive(Debug, Args)]
pub struct SplitArgs {
    /// Source file to decompose.
    #[arg(value_hint = ValueHint::FilePath, value_name = "FILE")]
    pub file: PathBuf,
    /// Print the plan without writing files.
    #[arg(long)]
    pub dry_run: bool,
    /// Name the sibling module instead of deriving it from the item.
    #[arg(long, value_name = "NAME")]
    pub target: Option<String>,
}

/// Available native helper actions (the non-shell sensor implementations).
#[derive(Debug, Subcommand)]
pub enum HelpersAction {
    /// Enforce conventional commits with lowercase subjects (commitlint sensor).
    Commitlint {
        /// Lint the single subject in FILE (git commit-msg hook).
        #[arg(
            long,
            value_hint = ValueHint::FilePath,
            value_name = "FILE",
            conflicts_with_all = ["count", "range"]
        )]
        message: Option<PathBuf>,
        /// History window size (default 1; env: `DO_HARNESS_COMMITLINT_COUNT`).
        #[arg(long, value_name = "N")]
        count: Option<usize>,
        /// Lint every subject in a git rev-list range.
        #[arg(long, value_name = "REV-RANGE")]
        range: Option<String>,
    },
    /// Dependency-direction and cargo-deny gate (deps sensor).
    Deps,
    /// Machine-readable CI workflow cost report and baseline validity check
    /// (ci-workflow-costs sensor).
    CiWorkflowCosts {
        /// Baseline metrics dataset (default:
        /// `plans/ci-workflow-costs.json` under the workspace root).
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        baseline: Option<PathBuf>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Validate the dataset and print the verdict instead of the report.
        #[arg(long)]
        check: bool,
    },
    /// `RustSec` advisory scan via cargo-audit (audit sensor).
    Audit {
        /// Extra arguments passed through to cargo audit.
        #[arg(last = true, value_name = "ARGS")]
        args: Vec<String>,
    },
    /// Non-placeholder email addresses in the shipped templates, skills, or
    /// `AGENTS.md` (privacy sensor).
    Privacy,
    /// Coherence gate for recorded `*-promotion` decisions against the shipped
    /// guardian-proxy default features (check-promotions sensor).
    Promotions,
    /// Prove the attacker-controlled ingest skills hold no dynamic-execution
    /// sink (untrusted-ingest sensor).
    UntrustedIngest,
    /// No shipped surface may name this repository where the current one is
    /// meant (repo-links sensor).
    RepoLinks {
        /// Prove both directions over a synthetic tree instead of scanning.
        #[arg(long)]
        self_test: bool,
    },
    /// Numeric literals that carry meaning must be named constants
    /// (magic-numbers sensor).
    MagicNumbers {
        /// Findings printed before the count; `0` prints every finding.
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
    },
}
mod arg_groups;
pub use arg_groups::*;

/// Available `do-harness setup` actions.
#[derive(Debug, Subcommand)]
pub enum SetupAction {
    /// Bootstrap the web audit pack: check the playwright/@axe-core/playwright/
    /// lighthouse peer dependencies, install what is missing, and patch
    /// `do-harness.toml` with the `WEB_AUDIT_*` environment block.
    Web {
        /// Skip the interactive install prompt and install missing dependencies.
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

/// Arguments for `do-harness distill`.
#[derive(Debug, Args)]
pub struct DistillArgs {
    /// Skill the heuristic belongs to.
    #[arg(long, value_name = "SKILL")]
    pub skill: Option<String>,
    /// Generalized pattern to record.
    #[arg(long)]
    pub pattern: Option<String>,
    /// When the pattern applies.
    #[arg(long)]
    pub description: Option<String>,
    /// Source trace id; required as evidence of a resolved fix.
    #[arg(long = "from-trace", value_name = "ID")]
    pub from_trace: Option<i64>,
    /// Generate a starter skill scaffold from recorded sensor strikes
    /// (AGENTS.md §6 steering loop) instead of distilling from a trace.
    #[arg(long = "from-strikes")]
    pub from_strikes: bool,
    /// Strike count at or above which a signature sculpts a scaffold
    /// (default: the fail-fast threshold).
    #[arg(long = "min-strikes", value_name = "N")]
    pub min_strikes: Option<i64>,
    /// Scope strike lookup to this task id.
    #[arg(long, value_name = "ID", requires = "from_strikes")]
    pub task: Option<i64>,
    /// Raise the skill's pass-rate bar after this recovery (review ticks anti-AI-slop checklist first).
    #[arg(long = "to-fixture")]
    pub to_fixture: bool,
    /// Perform dry run without modifying skill files.
    #[arg(long)]
    pub dry_run: bool,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
}
