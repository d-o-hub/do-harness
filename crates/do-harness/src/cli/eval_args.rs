//! Arguments for `do-harness eval`.
//!
//! Extracted from `cli/command.rs` to keep that file under the 500 LOC ceiling;
//! the flags are the same variant fields clap rendered before, so the generated
//! documentation and completions describe one command with one option table.

use clap::Args;

use crate::report::Format;

/// Skill validation, benchmark and planning switches for `do-harness eval`.
///
/// Independent flags rather than a state machine, the same shape `EvalOpts`
/// carries into the runner.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Args)]
pub struct EvalArgs {
    /// Restrict evaluation to this skill directory name.
    #[arg(long, value_name = "SKILL")]
    pub skill: Option<String>,
    /// Bless a fully green run: re-baseline graders and update pass-rate floor.
    #[arg(
        long,
        help = "Re-baseline graders and update pass-rate floor on green run"
    )]
    pub bless: bool,
    /// List available skills.
    #[arg(long)]
    pub list_skills: bool,
    /// Halt on first failing evaluation.
    #[arg(long)]
    pub fail_fast: bool,
    /// Perform dry-run evaluation.
    #[arg(long)]
    pub dry_run: bool,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
    /// Approver identity recorded with `--bless` (defaults to
    /// `DO_HARNESS_APPROVER` or the git user email).
    #[arg(long, value_name = "NAME")]
    pub approver: Option<String>,
    /// Skip the without-skill baseline run (no Skill Lift measured).
    #[arg(long)]
    pub no_lift: bool,
    /// Run once per eval case instead of the deterministic walkthrough.
    /// cwd is the sandbox root; the prompt is in `$DO_HARNESS_PROMPT` and
    /// on stdin. Captured output is redacted and bounded; stdout is saved
    /// to `agent_stdout.txt` for assertions.
    #[arg(long, value_name = "COMMAND")]
    pub agent_cmd: Option<String>,
    /// Kill an agent run after this many seconds.
    #[arg(long, value_name = "SECS", default_value_t = 600)]
    pub agent_timeout: u64,
    /// Pass NAME from the caller's environment into agent trials
    /// (repeatable). Unnamed inherited variables are scrubbed and HOME
    /// starts fresh per trial.
    #[arg(long = "agent-env", value_name = "NAME", requires = "agent_cmd")]
    pub agent_env: Vec<String>,
    /// Verify an external isolation mechanism (a container/VM wrapper)
    /// before any trial runs; a template with {cmd} (the agent command)
    /// and optional {root} (the sandbox path). A failed probe refuses the
    /// run instead of falling back to trusted-local.
    #[arg(
        long = "agent-executor",
        value_name = "COMMAND",
        requires = "agent_cmd"
    )]
    pub agent_executor: Option<String>,
    /// Declared network reach of isolated trials: `blocked` (default) or
    /// `inherited`; recorded in the report and checked by the probe.
    #[arg(
        long = "agent-network",
        value_name = "REACH",
        requires = "agent_executor"
    )]
    pub agent_network: Option<String>,
    /// Fail skills whose fixture has dataset-quality gaps (thin cases,
    /// no negative out-of-scope case).
    #[arg(long)]
    pub strict_fixtures: bool,
    /// Repeated trials per eval arm, each in a fresh sandbox (default: 1).
    #[arg(long, default_value_t = 1, value_name = "N")]
    pub trials: usize,
    /// Read-only drift diagnostics: report missing/duplicate case IDs,
    /// broken fixture and grader references, ungraded assertions, grader
    /// identity drift and uncovered mapped paths as review signals; run
    /// no trials, rewrite nothing, exit 0.
    #[arg(long, conflicts_with = "bless")]
    pub drift: bool,
    /// Plan which evals a committed change affects, read-only: resolve the
    /// revisions, match the changed paths against the `[eval-plan]`
    /// mappings and report the selected skills. Runs no trial, writes no
    /// state, and widens to the full suite whenever the change cannot be
    /// bounded.
    #[arg(
            long,
            requires = "base",
            conflicts_with_all = ["bless", "drift", "agent_cmd"]
        )]
    pub plan: bool,
    /// Base revision for `--plan`; the comparison point is its merge base
    /// with `--head`.
    #[arg(long, value_name = "REV", requires = "plan")]
    pub base: Option<String>,
    /// Head revision for `--plan` (default: `HEAD`).
    #[arg(long, value_name = "REV", requires = "plan")]
    pub head: Option<String>,
    /// Read-only history: list the eval runs the harness recorded, with the
    /// comparison identity each one was recorded under.
    #[arg(
        long,
        conflicts_with_all = ["bless", "drift", "plan", "agent_cmd"]
    )]
    pub history: bool,
    /// With `--history`, pair each skill's newest run with the newest earlier
    /// run recorded under the same identity and report the verdict.
    #[arg(long, requires = "history")]
    pub compare: bool,
    /// Runs listed per skill for `--history`.
    #[arg(long, value_name = "N", requires = "history", default_value_t = 20)]
    pub limit: u32,
    /// Compare two revisions on frozen cases and report per-case regressions.
    /// Runs the same case set against clean isolated snapshots of `--compare-base`
    /// and `--compare-head`; the caller's working tree is never touched.
    #[arg(
        long = "compare-revisions",
        requires = "compare_base",
        conflicts_with_all = ["bless", "drift", "plan", "history", "agent_cmd"]
    )]
    pub compare_revisions: bool,
    /// Base revision for `--compare-revisions` (the "before" side).
    #[arg(
        long = "compare-base",
        value_name = "REV",
        requires = "compare_revisions"
    )]
    pub compare_base: Option<String>,
    /// Head revision for `--compare-revisions` (default: `HEAD`).
    #[arg(
        long = "compare-head",
        value_name = "REV",
        requires = "compare_revisions"
    )]
    pub compare_head: Option<String>,
    /// Also discover a repository-root `SKILL.md` as a product skill alongside
    /// the tooling skills under `.agents/skills`. When a root skill exists and
    /// no explicit `--skill` is named, only the product skill is graded.
    #[arg(long = "root-skill", conflicts_with_all = ["bless", "drift"])]
    pub root_skill: bool,
    /// Select only the repository-root `SKILL.md`, ignoring `.agents/skills`.
    #[arg(long = "root-skill-only", conflicts_with_all = ["bless", "drift", "root_skill"])]
    pub root_skill_only: bool,
    /// Model name to record in the run identity for `--agent-cmd` trials. It is
    /// a declared label only: the harness never infers a model from a command.
    #[arg(long = "agent-model", value_name = "NAME", requires = "agent_cmd")]
    pub agent_model: Option<String>,
}
