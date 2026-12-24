//! Dataset taxonomy, fixture input declarations, and quality diagnostics.
//!
//! Thin datasets made the eval gate vacuous once: a skill with one assertion
//! and no out-of-scope case can score 1.00 while measuring nothing. The case
//! `kind` makes dataset intent explicit, and [`fixture_diagnostics`] names
//! the gaps so `eval --strict-fixtures` can refuse them.
//!
//! [`input_policy`] answers the other half of the same question — what the
//! subject is allowed to read. The grader owns `evals/` (assertions, expected
//! outcomes, the walkthrough); a `fixture_version: 2` fixture names the
//! repository paths its task legitimately needs, and the sandbox mirrors that
//! set instead of inferring one from prose (#805).

use std::path::{Component, Path, PathBuf};

use anyhow::{Result, bail};

use super::grading::SkillEvals;
use crate::eval_sandbox::InputPolicy;

/// Fixture contract version this binary reads and writes.
///
/// Version 2 added the declared agent-visible input allowlist. Version 1
/// fixtures stay readable: they declare nothing, so the sandbox keeps deriving
/// its mirrored paths from the skill's own text.
pub(super) const FIXTURE_VERSION: u32 = 2;

/// The oldest fixture contract this binary still understands.
const LEGACY_FIXTURE_VERSION: u32 = 1;

/// Serde default for a fixture that predates `fixture_version`.
pub(super) fn default_fixture_version() -> u32 {
    LEGACY_FIXTURE_VERSION
}

/// Resolves the agent-visible inputs a fixture declares.
///
/// A legacy fixture derives its mirrored paths from the skill's own text, which
/// is the pre-#805 behavior kept for compatibility. A declaring fixture must
/// name repository-relative paths that exist, and none of them may reach the
/// grader-private `evals/` tree of any skill: reading the expectations would
/// answer the task instead of measuring it.
pub(super) fn input_policy(real_root: &Path, evals: &SkillEvals) -> Result<InputPolicy> {
    validate_fixture(evals)?;
    let version = evals.fixture_version;
    if version < LEGACY_FIXTURE_VERSION {
        bail!(
            "fixture_version {version} is not a fixture contract this binary knows: \
             the oldest it reads is {LEGACY_FIXTURE_VERSION}"
        );
    }
    if version > FIXTURE_VERSION {
        bail!(
            "fixture declares fixture_version {version}, newer than the {FIXTURE_VERSION} this \
             binary reads: upgrade do-harness instead of dropping the unsupported declaration"
        );
    }
    if version == LEGACY_FIXTURE_VERSION {
        if !evals.agent_inputs.is_empty() {
            bail!(
                "fixture_version {LEGACY_FIXTURE_VERSION} ignores agent_inputs; set \
                 \"fixture_version\": {FIXTURE_VERSION} to declare the paths the subject may read"
            );
        }
        return Ok(InputPolicy::Derived);
    }
    let mut declared: Vec<String> = Vec::new();
    for entry in &evals.agent_inputs {
        // Trailing separators are the same path, and a file path spelled with
        // one would otherwise fail to resolve.
        let cleaned = entry.trim_end_matches(['/', '\\']).to_owned();
        let relative = declared_relative(&cleaned)?;
        let resolved = std::fs::canonicalize(real_root.join(&relative)).map_err(|err| {
            anyhow::anyhow!(
                "agent_inputs entry '{entry}' is not readable ({err}); declare a repository path \
                 that exists"
            )
        })?;
        if is_grader_private(&relative) || is_grader_private(&resolved) {
            bail!(
                "agent_inputs entry '{entry}' names the grader-private evals/ tree; assertions, \
                 expected outcomes and walkthroughs stay controller-only"
            );
        }
        if !declared.contains(&cleaned) {
            declared.push(cleaned);
        }
    }
    declared.sort();
    Ok(InputPolicy::Declared(declared))
}

/// Validates the fixture's task-level metadata.
///
/// The optional-assertion list is the only way an assertion stops deciding task
/// success, so a name that does not match one of the case's graded assertions is
/// a fixture defect: silently ignoring it would report a diagnostic assertion as
/// required, or a required one as optional.
pub(super) fn validate_fixture(evals: &SkillEvals) -> Result<()> {
    for case in &evals.evals {
        for optional in &case.optional_assertions {
            if !case.assertions.iter().any(|spec| spec == optional) {
                bail!(
                    "case {} marks '{optional}' optional, but no assertion of that case reads \
                     exactly that; name the assertion spec verbatim",
                    case.id
                );
            }
            if !crate::eval_assert::is_graded(optional) {
                bail!(
                    "case {} marks '{optional}' optional, but it is not a graded assertion; \
                     unprefixed strings never count as assertions",
                    case.id
                );
            }
        }
    }
    Ok(())
}

/// Validates one declared entry as a plain relative path inside the repository.
fn declared_relative(entry: &str) -> Result<PathBuf> {
    if entry.trim().is_empty() {
        bail!("agent_inputs carries an empty entry; each one must name a repository path");
    }
    let path = Path::new(entry);
    let escapes = path.is_absolute()
        || path
            .components()
            .filter(|component| !matches!(component, Component::CurDir))
            .any(|component| !matches!(component, Component::Normal(_)));
    if escapes {
        bail!(
            "agent_inputs entry '{entry}' must be a plain path inside the repository: no root, \
             no drive prefix, no '..'"
        );
    }
    Ok(path.to_path_buf())
}

/// Whether `path` passes through `<...>/.agents/skills/<name>/evals`.
///
/// The check is component-shaped rather than prefix-shaped so it also catches a
/// canonicalized symlink target outside the workspace root.
fn is_grader_private(path: &Path) -> bool {
    let components: Vec<&std::ffi::OsStr> = path
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    components
        .windows(4)
        .any(|window| window[0] == ".agents" && window[1] == "skills" && window[3] == "evals")
}

/// Dataset intent of one eval case.
///
/// The taxonomy follows the evaluation-model split: explicit cases name the
/// skill or its task, implicit cases need it without naming it, contextual
/// cases mix it with other harness machinery, negative cases are out-of-scope
/// requests where the skill must stay unloaded, and gotchas cases carry
/// *negative knowledge* — a known trap where the run must observably avoid the
/// wrong action. The last one is where unsolved, non-green lessons live: a
/// gotchas case is provable even though no positive fix ever passed, because
/// its assertions are negative (`absent:` / `not-contains:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum EvalKind {
    /// Direct request naming the skill or its task.
    #[default]
    Explicit,
    /// Task needs the skill but does not name it.
    Implicit,
    /// Multi-step task mixing the skill with other harness machinery.
    Contextual,
    /// Out-of-scope request: the skill must not load or act.
    Negative,
    /// Known trap: the run must observably avoid a recorded wrong action.
    Gotchas,
}

impl EvalKind {
    /// Lowercase wire name shared by fixtures, reports, and JSON output.
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Explicit => "explicit",
            Self::Implicit => "implicit",
            Self::Contextual => "contextual",
            Self::Negative => "negative",
            Self::Gotchas => "gotchas",
        }
    }
}

/// Dataset-quality findings for a parsed fixture.
///
/// Thin datasets made the eval gate vacuous once: a skill with one assertion
/// and no out-of-scope case can score 1.00 while measuring nothing. These
/// diagnostics name the gaps; `eval --strict-fixtures` turns them into gate
/// failures so the corpus cannot silently regress.
pub(super) fn fixture_diagnostics(evals: &SkillEvals, mode: AgentMode) -> Vec<String> {
    let mut out = Vec::new();
    if evals.evals.is_empty() {
        out.push("no eval cases".to_owned());
        return out;
    }
    if !evals
        .evals
        .iter()
        .any(|case| case.kind == EvalKind::Negative)
    {
        out.push("no negative (out-of-scope) case".to_owned());
    }
    for case in &evals.evals {
        if !case
            .assertions
            .iter()
            .any(|spec| crate::eval_assert::is_graded(spec))
        {
            out.push(format!("case {} has no graded assertions", case.id));
        } else if !case
            .assertions
            .iter()
            .any(|spec| crate::eval_assert::is_graded(spec) && case.requires(spec))
        {
            // A case whose every assertion is optional cannot be done or not
            // done: the task-level report counts it as ungraded, not as a pass.
            out.push(format!(
                "case {} has no required assertion; its task success is ungraded",
                case.id
            ));
        }
        // A gotchas case exists to prove the wrong action was NOT taken, so it
        // must carry at least one negative assertion; a positive-only "gotchas"
        // case measures nothing the other kinds do not.
        if case.kind == EvalKind::Gotchas && !case.assertions.iter().any(|spec| is_negative(spec)) {
            out.push(format!(
                "case {} is kind=gotchas but has no negative (absent:/not-contains:) assertion",
                case.id
            ));
        }
    }
    // Behavior-insensitivity, agent mode only. With `--agent-cmd` an external
    // agent is the executor, so assertions satisfied by (a) a zero exit, (b)
    // guidance mirrored into the sandbox, or (c) paths nothing creates would
    // score the same for a do-nothing agent as for a real one -- the fixture
    // would measure file presence, not behavior. In deterministic mode the
    // walkthrough is the executor and always runs, so its residue is a genuine
    // behavior signal and this check does not apply.
    if mode == AgentMode::Agent
        && !evals
            .evals
            .iter()
            .any(|case| reads_executor_output(case, mode))
    {
        out.push(
            "no assertion reads executor output (agent_stdout.txt) or artifact the agent \
             must create: with --agent-cmd a do-nothing agent would score the same as a \
             real one, so any lift from this fixture measures file presence, not behavior"
                .to_owned(),
        );
    }
    out
}

/// Whether a case asserts on something only a real executor produces.
///
/// Mode matters. In deterministic mode the walkthrough is the executor, so
/// `walk:` and assertions on walkthrough residue are genuine behavior signals.
/// In agent mode the walkthrough never runs, so those same assertions are
/// *dead* (they always fail) and only `cli:`, `db:`, `agent_stdout.txt`, and a
/// `not-contains:` on a file the agent itself must create can discriminate a
/// real agent from a do-nothing one.
fn reads_executor_output(case: &super::grading::EvalCase, mode: AgentMode) -> bool {
    case.assertions.iter().any(|spec| {
        if spec.starts_with("cli:") || spec.starts_with("db:") {
            return true;
        }
        if spec.contains("agent_stdout.txt") {
            return true;
        }
        if spec.starts_with("not-contains:") {
            return mode == AgentMode::Deterministic;
        }
        false
    })
}

/// Which executor the fixture is being judged for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AgentMode {
    /// The hermetic walkthrough runs and produces residue.
    Deterministic,
    /// No walkthrough: an external agent command runs per case.
    Agent,
}

/// Whether a graded assertion expresses a negative expectation.
///
/// `absent:` proves an artifact was not created; `not-contains:` proves an
/// artifact that must exist omits a forbidden action or value.
fn is_negative(spec: &str) -> bool {
    spec.starts_with("absent:") || spec.starts_with("not-contains:")
}
