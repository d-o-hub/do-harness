//! Options bag for one `do-harness eval` invocation.

use std::path::Path;

use crate::report::Format;

/// A read-only planning request: which evals one committed change affects.
///
/// Both revisions are named, and the comparison is their merge base, so a plan
/// never depends on where `HEAD` happens to point beyond the flag.
#[derive(Debug, Clone, Copy)]
pub struct PlanRequest<'a> {
    /// Base revision the change is compared against.
    pub base: &'a str,
    /// Head revision of the comparison (`HEAD` unless named).
    pub head: &'a str,
    /// Explicit `--config` file, when the caller named one.
    pub config: Option<&'a Path>,
}

/// How skill discovery treats a repository-root `SKILL.md` (#895).
///
/// Default discovery only looks under `.agents/skills`. Root selection is
/// opt-in so a repository that happens to carry a root `SKILL.md` for other
/// reasons does not silently change what `eval` grades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RootSelection {
    /// Only discover skills under `.agents/skills` (the historical default).
    #[default]
    NestedOnly,
    /// Also discover a root-level `SKILL.md` as a product skill. When present
    /// and no explicit `--skill` is named, the product skill is selected alone.
    IncludeRoot,
    /// Select only the root-level `SKILL.md`, ignoring `.agents/skills`.
    RootOnly,
}

/// A revision-comparison request: run the same frozen cases on two revisions
/// and report per-case regressions (#884).
///
/// Both revisions are resolved to commits and evaluated in clean isolated
/// snapshots; the caller's working tree is never touched. The case set, grader,
/// and execution policy are frozen from the base revision so the comparison
/// measures the subject change, not a grader edit.
#[derive(Debug, Clone, Copy)]
pub struct CompareRequest<'a> {
    /// Base revision (the "before" side of the comparison).
    pub base: &'a str,
    /// Head revision (the "after" side; `HEAD` unless named).
    pub head: &'a str,
}

/// Switches for one `do-harness eval --history` invocation.
///
/// History is read-only: it lists recorded runs and, with `compare`, verdicts
/// the pairs whose comparison identities agree.
#[derive(Debug, Clone, Copy)]
pub struct HistoryRequest {
    /// Pair each skill's latest run with the previous eligible run.
    pub compare: bool,
    /// Runs listed per skill.
    pub limit: u32,
}

/// Options for one `do-harness eval` invocation.
///
/// Deliberately a flat options bag (like `VerifyOpts`); the boolean fields
/// are independent CLI switches, not a state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub struct EvalOpts<'a> {
    /// Restrict evaluation to this skill directory name.
    pub skill: Option<&'a str>,
    /// Re-baseline graders and ratchet floors on a fully green run.
    pub bless: bool,
    /// List available skills and exit.
    pub list_skills: bool,
    /// Halt on the first failing skill.
    pub fail_fast: bool,
    /// Skip execution (report only).
    pub dry_run: bool,
    /// Output format.
    pub format: Format,
    /// Approver identity recorded with `bless`.
    pub approver: Option<&'a str>,
    /// Skip the without-skill baseline run.
    pub no_lift: bool,
    /// External agent command run once per case instead of the walkthrough.
    pub agent_cmd: Option<&'a str>,
    /// Environment variable names the caller explicitly allowed into agent
    /// trials; everything inherited but unnamed is scrubbed (#805).
    pub agent_env: &'a [String],
    /// External executor template (with `{cmd}`) that must verify before any
    /// trial runs; `None` means a trusted-local run.
    pub agent_executor: Option<&'a str>,
    /// Declared network reach of isolated trials (`blocked` or `inherited`).
    pub agent_network: Option<&'a str>,
    /// Kill an agent run after this many seconds.
    pub agent_timeout_secs: u64,
    /// Fail skills whose fixture has dataset-quality gaps.
    pub strict_fixtures: bool,
    /// Repeated trials per arm, each in a fresh sandbox (default: 1).
    pub trials: usize,
    /// Read-only drift diagnostics: report review signals, run nothing.
    pub drift: bool,
    /// Read-only planning: select the evals a revision pair affects, run none.
    pub plan: Option<PlanRequest<'a>>,
    /// Read-only history: list recorded runs, optionally compared in pairs.
    pub history: Option<HistoryRequest>,
    /// Revision comparison: run frozen cases on base and head, report per-case
    /// regressions (#884).
    pub compare: Option<CompareRequest<'a>>,
    /// How skill discovery treats a repository-root `SKILL.md` (#895).
    pub root_selection: RootSelection,
    /// Model name the caller declared for agent trials; never inferred.
    pub agent_model: Option<&'a str>,
}
