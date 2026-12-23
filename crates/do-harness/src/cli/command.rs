//! Subcommand definitions for the `do-harness` CLI.
//!
//! Extracted from `cli.rs` so the root type and the dispatch surface stay
//! under the 500-LOC ceiling as the command set grows.

use std::path::PathBuf;

use clap::{Subcommand, ValueHint};

use crate::init;
use crate::report::Format;

use super::LearnArgs;
use super::actions::{
    CleanupArgs, DesignReviewAction, DoctorAction, ErrorsAction, FeedbackAction, HelpersAction,
    HookAction, JobAction, MetricsAction, PrAction, SetupAction, SkillsAction, TaskAction,
    TraceAction,
};

/// Available subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print CLI version information.
    Version {
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Run computational sensors.
    ///
    /// Exit codes: 0 when every selected sensor passed, 1 when a sensor ran and
    /// failed, and 2 when the run could not be judged — a usage or config
    /// error, or every selected sensor was unrunnable (its program could not be
    /// spawned, its argv was empty, or a declared argv path was missing). A
    /// mixed run stays 1; the JSON report lists unrunnable sensors in a
    /// top-level `unrunnable` array beside `failed`.
    #[command(visible_alias = "check")]
    Verify(#[command(flatten)] super::actions::VerifyArgs),
    /// Migrate do-harness.toml to the current configuration schema.
    Migrate(#[command(flatten)] super::actions::MigrateArgs),
    /// List sensor names.
    #[command(visible_alias = "ls")]
    List(#[command(flatten)] super::actions::ListArgs),
    /// Report which scenarios, sensors, and checks an observed change
    /// invalidates, without running anything.
    ///
    /// Revalidation is advisory: it maps working-tree or committed-range
    /// changes onto the optional requirement-to-scenario mapping and the
    /// sensor `when-changed` contract, and reports affected scenario and
    /// sensor identifiers, invalidation reasons, and the next required
    /// checks. Evidence verdicts and freshness stay owned by `verify` and
    /// `status`. While a scenario mapping is configured, a change no declared
    /// input accounts for conservatively requires the full configured sensor
    /// set; the report always exits 0.
    Revalidate {
        /// Report scope for this development signal set (default: all sensors).
        #[arg(long, value_name = "SET")]
        set: Option<String>,
        /// Typed revalidation input file (JSON, schema version 1): paths an
        /// external trigger observed as changed, and whether that inventory
        /// is provably complete.
        #[arg(
            long,
            value_name = "FILE",
            value_hint = ValueHint::FilePath,
            conflicts_with_all = ["changed", "since"]
        )]
        input: Option<PathBuf>,
        /// Observe working-tree changes.
        #[arg(long)]
        changed: bool,
        /// Observe the committed range `merge-base(<REF>, HEAD)..HEAD`.
        #[arg(long, value_name = "REF")]
        since: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Explain which sensors the current change selects, without running them.
    Explain {
        /// Explain this development signal set (default: all sensors).
        #[arg(long, value_name = "SET")]
        set: Option<String>,
        /// Select by working-tree change instead of listing everything.
        #[arg(long)]
        changed: bool,
        /// Select by the committed range `merge-base(<REF>, HEAD)..HEAD`.
        #[arg(long, value_name = "REF")]
        since: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Lint the feedforward guides (AGENTS.md and skills) against the sensors.
    Lint(#[command(flatten)] super::actions::LintArgs),
    /// Report verification evidence freshness without running sensors.
    Status {
        /// Check evidence for this development signal set.
        #[arg(long, value_name = "SET")]
        set: Option<String>,
        /// Read evidence from this file instead of the default artifact.
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        evidence: Option<PathBuf>,
        /// Require evidence for the committed range `merge-base(<REF>, HEAD)..HEAD`.
        #[arg(long, value_name = "REF")]
        since: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Refresh `origin/main` and reconcile the local `main` branch.
    ///
    /// Fetches with the same refspec as the harness `latest-main.sh` helper,
    /// fast-forwards only a clean, strictly-behind `main`, and never stashes,
    /// rebases, or resets unless `--reset-diverged` is passed. Exit codes: 0
    /// when the fetch/sync completed, 1 when a dirty or diverged checkout was
    /// refused, and 2 when git, the remote, or the config could not be read.
    #[command(visible_alias = "latest-main")]
    Sync {
        /// Check out `main` first when the current branch is clean.
        #[arg(long)]
        switch: bool,
        /// Query the advertised `origin/main` without fetching or switching.
        #[arg(long, conflicts_with_all = ["switch", "reset_diverged"])]
        read_only: bool,
        /// Back up and hard-reset a diverged `main` onto `origin/main`
        /// (implies switching to `main`; refuses a dirty worktree).
        #[arg(long, conflicts_with = "read_only")]
        reset_diverged: bool,
        /// Include verification evidence freshness (no sensors run).
        #[arg(long)]
        status: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Deterministic PR analysis (read-only; works in any git repository).
    Pr {
        #[command(subcommand)]
        action: PrAction,
    },
    /// Inspect and select skills by progressive disclosure.
    Skills {
        #[command(subcommand)]
        action: SkillsAction,
    },
    /// Apply pending database migrations.
    InitDb {
        /// Report pending migrations and exit non-zero when any are pending.
        #[arg(long)]
        check: bool,
        /// Report pending migrations without applying them (exit 0).
        #[arg(long)]
        dry_run: bool,
        /// Skip the interactive confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },
    /// Seed invariants from plans/invariants.json.
    Seed {
        /// Delete invariants no longer present in plans/invariants.json.
        #[arg(long)]
        prune: bool,
    },
    /// Scaffold a harness workspace in a target directory.
    Init {
        /// Language pack to scaffold (default: detect from the repository).
        #[arg(long, value_enum, value_name = "LANG")]
        language: Option<init::Language>,
        /// Overwrite existing files.
        #[arg(long)]
        force: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Do not seed invariants.
        #[arg(long)]
        no_seed: bool,
        /// Minimal setup without extra skills.
        #[arg(long)]
        minimal: bool,
        /// Skip creating/modifying .gitignore.
        #[arg(long)]
        no_gitignore: bool,
        /// Inspect repository and report candidate signals without writing files.
        #[arg(long)]
        inspect: bool,
    },
    /// Configure optional web pack dependencies and environment after `init`.
    Setup {
        #[command(subcommand)]
        action: SetupAction,
    },
    /// Inspect and export task state.
    Task {
        #[command(subcommand)]
        action: TaskAction,
    },
    /// Record and list interaction traces.
    Trace {
        #[command(subcommand)]
        action: TraceAction,
    },
    /// Extract a heuristic from a resolved trace into a skill.
    /// Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md).
    Distill(#[command(flatten)] super::actions::DistillArgs),
    /// Inspect and clear fail-fast error signatures.
    Errors {
        #[command(subcommand)]
        action: ErrorsAction,
    },
    /// Report line-of-code state for the 500-LOC invariant.
    #[command(after_help = super::loc_help::LOC_HELP)]
    Loc(#[command(flatten)] super::actions::LocArgs),
    /// Extract a large top-level item into a sibling module.
    Split(#[command(flatten)] super::actions::SplitArgs),
    /// Run the shipped helper sensors natively
    /// (commitlint/deps/audit/magic-numbers).
    Helpers {
        #[command(subcommand)]
        action: HelpersAction,
    },
    /// Validate skill structure and benchmark skill evals.
    Eval {
        /// Restrict evaluation to this skill directory name.
        #[arg(long, value_name = "SKILL")]
        skill: Option<String>,
        /// Bless a fully green run: re-baseline graders and update pass-rate floor.
        #[arg(
            long,
            help = "Re-baseline graders and update pass-rate floor on green run"
        )]
        bless: bool,
        /// List available skills.
        #[arg(long)]
        list_skills: bool,
        /// Halt on first failing evaluation.
        #[arg(long)]
        fail_fast: bool,
        /// Perform dry-run evaluation.
        #[arg(long)]
        dry_run: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Approver identity recorded with `--bless` (defaults to
        /// `DO_HARNESS_APPROVER` or the git user email).
        #[arg(long, value_name = "NAME")]
        approver: Option<String>,
        /// Skip the without-skill baseline run (no Skill Lift measured).
        #[arg(long)]
        no_lift: bool,
        /// Run once per eval case instead of the deterministic walkthrough.
        /// cwd is the sandbox root; the prompt is in `$DO_HARNESS_PROMPT` and
        /// on stdin. Captured output is redacted and bounded; stdout is saved
        /// to `agent_stdout.txt` for assertions.
        #[arg(long, value_name = "COMMAND")]
        agent_cmd: Option<String>,
        /// Kill an agent run after this many seconds.
        #[arg(long, value_name = "SECS", default_value_t = 600)]
        agent_timeout: u64,
        /// Pass NAME from the caller's environment into agent trials
        /// (repeatable). Unnamed inherited variables are scrubbed and HOME
        /// starts fresh per trial.
        #[arg(long = "agent-env", value_name = "NAME", requires = "agent_cmd")]
        agent_env: Vec<String>,
        /// Verify an external isolation mechanism (a container/VM wrapper)
        /// before any trial runs; a template with {cmd} (the agent command)
        /// and optional {root} (the sandbox path). A failed probe refuses the
        /// run instead of falling back to trusted-local.
        #[arg(
            long = "agent-executor",
            value_name = "COMMAND",
            requires = "agent_cmd"
        )]
        agent_executor: Option<String>,
        /// Declared network reach of isolated trials: `blocked` (default) or
        /// `inherited`; recorded in the report and checked by the probe.
        #[arg(
            long = "agent-network",
            value_name = "REACH",
            requires = "agent_executor"
        )]
        agent_network: Option<String>,
        /// Fail skills whose fixture has dataset-quality gaps (thin cases,
        /// no negative out-of-scope case).
        #[arg(long)]
        strict_fixtures: bool,
        /// Repeated trials per eval arm, each in a fresh sandbox (default: 1).
        #[arg(long, default_value_t = 1, value_name = "N")]
        trials: usize,
        /// Read-only drift diagnostics: report missing/duplicate case IDs,
        /// broken fixture and grader references, ungraded assertions, grader
        /// identity drift and uncovered mapped paths as review signals; run
        /// no trials, rewrite nothing, exit 0.
        #[arg(long, conflicts_with = "bless")]
        drift: bool,
    },
    /// Manage git hooks that run `do-harness verify`.
    Hook {
        #[command(subcommand)]
        action: HookAction,
    },
    /// Run diagnostic checks on binary resolution and git hook health.
    Doctor {
        /// Optional doctor diagnostic action (`pr-policy`).
        #[command(subcommand)]
        action: Option<DoctorAction>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Strictly enforce warning checks as failures.
        #[arg(long)]
        strict: bool,
        /// Opt-in client capability profile (JSON). Default diagnostics are
        /// unchanged when it is omitted.
        #[arg(long, value_name = "FILE")]
        client_profile: Option<PathBuf>,
        /// Run the profile's pinned observation adapter instead of reading
        /// recorded observations. Requires `--client-profile`.
        #[arg(long, requires = "client_profile")]
        client_probe: bool,
    },
    /// Report harness trends: sensor stats, strikes, eval pass-rate history.
    Metrics {
        /// Report the PR loop instead: `metrics pr --repo OWNER/NAME`.
        #[command(subcommand)]
        action: Option<MetricsAction>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Filter by sensor name.
        #[arg(long, value_name = "SENSOR")]
        sensor: Option<String>,
        /// Filter by skill name.
        #[arg(long, value_name = "SKILL")]
        skill: Option<String>,
        /// Filter metrics since a Unix timestamp in seconds.
        #[arg(long, value_name = "UNIX_SECONDS")]
        since: Option<String>,
        /// Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`).
        /// Defaults to the current git branch.
        #[arg(long, value_name = "SCOPE")]
        scope: Option<String>,
        /// Filter by task id (equivalent to `--scope task:<ID>`).
        #[arg(long, value_name = "ID", conflicts_with = "scope")]
        task: Option<i64>,
        /// Filter by branch name (equivalent to `--scope branch:<NAME>`).
        #[arg(long, value_name = "BRANCH", conflicts_with = "scope")]
        branch: Option<String>,
        /// Aggregate across all workstreams and scopes.
        #[arg(long, conflicts_with_all = ["scope", "task", "branch"])]
        all: bool,
    },
    /// Export recorded sensor executions (durations, exit codes, failures).
    Report(#[command(flatten)] super::actions::ReportArgs),
    /// Render an offline timeline of saved verification attempts (issue #647).
    Timeline(#[command(flatten)] super::actions::TimelineArgs),
    /// Scaffold and validate a new sensor entry.
    Sensor(#[command(flatten)] super::actions::SensorArgs),
    /// Draft skill/guide updates from sensors that keep firing (never applies them).
    Learn {
        /// Draft arguments (`--draft` is required; the command writes nothing).
        #[command(flatten)]
        args: LearnArgs,
    },
    /// Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory).
    Overlap {
        /// Cosine similarity at or above which a pair prints as WARN.
        #[arg(long, default_value_t = crate::overlap::DEFAULT_THRESHOLD)]
        threshold: f64,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Prune old beats and compact the state database.
    Maintenance {
        /// Delete beats older than this many days (keeps the most recent per task).
        #[arg(long, value_name = "DAYS")]
        prune_beats: Option<i64>,
        /// Minimum most-recent beats kept per task when pruning.
        #[arg(long, value_name = "N", default_value_t = 20)]
        keep_per_task: i64,
    },
    /// Reclaim build output, checkout worktrees, or orphaned checkouts.
    ///
    /// A candidate is reclaimed only when its branch is provably merged into
    /// the fetched `origin/main` and nothing is using its build tree. A safety
    /// refusal is reported and left untouched; an unprovable candidate exits 1.
    ///
    /// The default pass reclaims the build tree and then removes the checkout,
    /// so the reported total counts both; a checkout that holds ignored files
    /// outside its build tree is refused rather than deleted.
    ///
    /// One pass per invocation:
    ///   cleanup [--keep N] [--worktree PATH] [--target-dir PATH]
    ///           [--include-shared] [--optimistic]
    ///   cleanup --worktrees [--base REF] [--unmerged-checkouts] [--apply]
    ///   cleanup --orphans [--scan-root PATH] [--rescue PATH]
    ///           [--unmerged-checkouts] [--apply]
    Cleanup(CleanupArgs),
    /// Release tooling: derive the next version, and compose, validate, and
    /// seed the `GitHub` Release body.
    Release {
        #[command(subcommand)]
        action: super::ReleaseAction,
    },
    /// Verify the CLI-generated documentation blocks; `--write` rewrites them.
    Docs {
        #[command(subcommand)]
        action: super::DocsAction,
    },
    /// Guard the architecture decision record (`plans/invariants.json`).
    Invariants {
        #[command(subcommand)]
        action: super::InvariantsAction,
    },
    /// Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act.
    Compliance {
        /// Filter framework (owasp, nist, eu, soc; hyphenated ids accepted).
        #[arg(long)]
        framework: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Recompute workflow event hash chain and report first divergence.
    AuditChain {
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Derive DORA deployment metrics from git history (deterministic, read-only).
    Dora {
        /// Rolling window in days (overrides the pinned policy for this run).
        #[arg(long, value_name = "DAYS")]
        days: Option<i64>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Persist the snapshot into the state database.
        #[arg(long)]
        record: bool,
        /// Where the numbers come from.
        #[arg(long, value_enum, default_value_t = crate::dora::Source::Git)]
        source: crate::dora::Source,
        /// Measurement clock as Unix seconds (default: system clock).
        #[arg(long, value_name = "UNIX_SECONDS")]
        now: Option<i64>,
    },
    /// Explain a CI run's failures and cancellations with local repro commands.
    #[command(visible_alias = "ci")]
    CiExplain {
        /// Workflow run ID or the run's URL.
        #[arg(value_name = "RUN_ID")]
        run_id: String,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Generate shell completions.
    Completions {
        /// Target shell (bash, zsh, fish, powershell, elvish).
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
    /// Generate man page documentation.
    Man {
        /// Output directory for man pages.
        #[arg(value_hint = ValueHint::DirPath, value_name = "DIR")]
        dir: PathBuf,
    },
    /// Manage impact-gated feedback and issue proposals.
    Feedback {
        #[command(subcommand)]
        action: FeedbackAction,
    },
    /// Run and inspect explicitly invoked unattended jobs.
    Job {
        #[command(subcommand)]
        action: JobAction,
    },
    /// Run an opt-in fresh-context design review (works in any git
    /// repository).
    ///
    /// Assembles a frozen packet from a pinned design document, launches one
    /// fresh reviewer process with a scrubbed environment, and records a
    /// sanitized outcome (`success_with_findings`, `success_zero_findings`,
    /// `failure`, `timeout`, `not_run`, or `unverified`). Explicit opt-in: a
    /// reviewer runs only when `--reviewer-command-json` names its argv, and
    /// no model is launched by default.
    DesignReview {
        #[command(subcommand)]
        action: DesignReviewAction,
    },
}
