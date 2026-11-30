//! Versioned, repository-authored task guard bindings.
//!
//! A binding is a method-level conjunction evaluated at one transition. The
//! `advance`/`complete` transitions read task-scoped sensor evidence inside the
//! writer's transaction; `add` reads the *configured* adoption-contract version,
//! because a task that does not exist yet has no task-scoped evidence to read
//! (`sensor.fresh_pass` on `add` is a configuration error, not an unknown).
//!
//! Method selection is the earliest phase a guard can observe, and it is the
//! cheapest place to refuse a task whose repository does not declare the
//! contract version the method requires. The rule is therefore evaluated twice:
//! once as a preview (`task add --dry-run`, which writes nothing) and once inside
//! the insert transaction, where a configuration or policy edit between the two
//! observations fails closed instead of producing a task whose guard never held.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use do_harness_db::{TaskGuardDecision, TaskGuardInput, TaskGuardVerdict};
use do_harness_types::{Method, TaskRecord};
use serde::Deserialize;

const POLICY: &str = "plans/task-guards.json";
const VERSION: u32 = 1;
const MAX_BINDINGS: usize = 128;
const MAX_PREDICATES: usize = 16;
/// Upper bound on the policy file, matching every other bounded policy read:
/// a guard policy is a hand-written list, not a data feed.
const MAX_POLICY_BYTES: u64 = 256 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    schema_version: u32,
    mode: Mode,
    bindings: Vec<Binding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Advisory,
    Enforce,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    method: String,
    transition: Transition,
    subtask: Option<String>,
    all: Vec<Predicate>,
    #[serde(rename = "otherwise")]
    _otherwise: Otherwise,
}

#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum Transition {
    Add,
    Advance,
    Complete,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Otherwise {
    Reject,
}

#[derive(Deserialize)]
#[serde(tag = "predicate", deny_unknown_fields)]
enum Predicate {
    #[serde(rename = "sensor.fresh_pass")]
    FreshPass { sensor: String },
    #[serde(rename = "config.contract_version")]
    ContractVersion { version: String },
}

/// One evaluated `config.contract_version` predicate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ContractVersionDecision {
    /// The version the policy requires.
    pub expected: String,
    /// The version the configuration declares, when it declares one.
    pub observed: Option<String>,
    /// Whether a non-`Satisfied` verdict refuses the insert.
    pub enforce: bool,
    /// The observed outcome.
    pub verdict: TaskGuardVerdict,
    /// Stable machine-readable reason.
    pub reason: &'static str,
}

/// The guard facts an insert stores, compares across the transaction, and
/// reports. Reads only: no task row exists yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AddGuardFacts {
    /// Policy identity, so an edit between the two observations is visible.
    pub policy_fingerprint: Option<String>,
    /// Declared contract version, when the configuration declares one.
    pub contract_version: Option<String>,
    /// Every applicable predicate's decision, in declaration order.
    pub decisions: Vec<ContractVersionDecision>,
}

/// Reads the guard policy, or `None` when the repository has none.
///
/// The file is a policy, not data: it must be a real regular file (no symlink,
/// no device, no directory), inside the repository root, and bounded — the same
/// containment rules every other policy read in this tree applies. An absent
/// file keeps the pre-guard behaviour; every other failure is a configuration
/// error, so a policy that cannot be read never degrades into "no guards".
fn load_policy(root: &Path) -> Result<Option<(Policy, Vec<u8>)>> {
    let path = root.join(POLICY);
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err).context(POLICY),
    };
    ensure!(
        metadata.file_type().is_file(),
        "{POLICY} must be a regular file"
    );
    ensure!(
        metadata.len() <= MAX_POLICY_BYTES,
        "{POLICY} is larger than {MAX_POLICY_BYTES} bytes"
    );
    let canonical =
        std::fs::canonicalize(&path).with_context(|| format!("{POLICY} canonicalize"))?;
    let canonical_root = std::fs::canonicalize(root).context("repository root canonicalize")?;
    ensure!(
        canonical.starts_with(&canonical_root),
        "{POLICY} resolves outside the repository root"
    );
    let bytes = std::fs::read(&canonical).with_context(|| POLICY.to_string())?;
    ensure!(
        bytes.len() as u64 <= MAX_POLICY_BYTES,
        "{POLICY} is larger than {MAX_POLICY_BYTES} bytes"
    );
    let policy: Policy = serde_json::from_slice(&bytes).with_context(|| POLICY.to_string())?;
    ensure!(policy.schema_version == VERSION, "unsupported guard schema");
    ensure!(
        !policy.bindings.is_empty() && policy.bindings.len() <= MAX_BINDINGS,
        "guard policy needs 1 to {MAX_BINDINGS} bindings"
    );
    Ok(Some((policy, bytes)))
}

pub(super) fn snapshot(
    root: &Path,
    task: &TaskRecord,
    complete: bool,
    methods: &[Method],
    cfg: &crate::config::Config,
    config_bytes: Option<&[u8]>,
) -> Result<(Option<String>, Vec<TaskGuardInput>)> {
    let Some((policy, bytes)) = load_policy(root)? else {
        return Ok((None, Vec::new()));
    };

    let sensors = cfg.effective_sensors();
    let transition = if complete {
        Transition::Complete
    } else {
        Transition::Advance
    };
    let mut keys = BTreeSet::new();
    let mut inputs = Vec::new();
    for binding in &policy.bindings {
        let method = crate::methods::find_method(methods, &binding.method)
            .with_context(|| format!("unknown guard method '{}'", binding.method))?;
        ensure!(
            !binding.all.is_empty() && binding.all.len() <= MAX_PREDICATES,
            "guard needs 1 to {MAX_PREDICATES} predicates"
        );
        // Every binding is validated on every transition, so one malformed entry
        // fails closed here instead of lying dormant until its phase runs.
        let subtask = match (binding.transition, &binding.subtask) {
            (Transition::Complete | Transition::Add, None) => None,
            (Transition::Advance, Some(name)) => Some(
                method
                    .subtasks
                    .iter()
                    .position(|s| &s.name == name)
                    .with_context(|| {
                        format!("unknown guard subtask '{name}' on '{}'", binding.method)
                    })?,
            ),
            (Transition::Add, Some(_)) => {
                anyhow::bail!("a method-level 'add' guard cannot name a subtask")
            }
            _ => anyhow::bail!(
                "advance guards require a subtask; completion guards apply to the method"
            ),
        };
        ensure!(
            keys.insert((&binding.method, binding.transition, subtask)),
            "duplicate guard binding"
        );
        match binding.transition {
            Transition::Add => {
                // A task that does not exist has no task-scoped evidence, so the
                // only predicate an `add` guard can carry is the configured
                // contract version. `add` is evaluated by `add_facts`, not here.
                for predicate in &binding.all {
                    let Predicate::ContractVersion { version } = predicate else {
                        anyhow::bail!(
                            "sensor.fresh_pass cannot guard 'add': the task has no evidence yet; use config.contract_version"
                        );
                    };
                    crate::config::validate_contract_version(version).with_context(|| {
                        format!("guard predicate config.contract_version in '{POLICY}'")
                    })?;
                }
                continue;
            }
            Transition::Advance | Transition::Complete => {}
        }

        let applies = task.method.as_ref() == Some(&binding.method)
            && transition == binding.transition
            && subtask.is_none_or(|index| usize::try_from(task.subtask_index) == Ok(index));
        let mut seen = BTreeSet::new();
        for predicate in &binding.all {
            let Predicate::FreshPass { sensor } = predicate else {
                anyhow::bail!(
                    "config.contract_version is an 'add' predicate, not a transition guard"
                );
            };
            ensure!(seen.insert(sensor), "duplicate guard sensor '{sensor}'");
            let spec = sensors
                .iter()
                .find(|spec| &spec.name == sensor)
                .with_context(|| format!("unknown guard sensor '{sensor}'"))?;
            if applies {
                inputs.push(TaskGuardInput {
                    sensor: sensor.clone(),
                    digest: crate::provenance::sensor_digest(root, spec, config_bytes, None),
                    enforce: matches!(policy.mode, Mode::Enforce),
                });
            }
        }
    }
    Ok((
        Some(crate::fingerprint::config_digest(Some(&bytes))),
        inputs,
    ))
}

/// Evaluates the `add`-phase conjunction for `method` and refuses an enforced
/// predicate that is not satisfied.
///
/// The returned facts are what the insert transaction stores and compares across
/// the write, so a policy or `contract_version` edit between the pre-check and
/// the commit fails closed. A repository with no policy — or a method no binding
/// names — returns empty decisions and inserts freely, which is the pre-guard
/// behaviour.
pub(super) fn add_facts(
    root: &Path,
    method: Option<&str>,
    methods: &[Method],
    cfg: &crate::config::Config,
) -> Result<AddGuardFacts> {
    let observed = cfg.contract_version.clone();
    let Some((policy, bytes)) = load_policy(root)? else {
        return Ok(AddGuardFacts {
            policy_fingerprint: None,
            contract_version: observed,
            decisions: Vec::new(),
        });
    };
    let enforce = matches!(policy.mode, Mode::Enforce);
    let mut keys = BTreeSet::new();
    let mut decisions = Vec::new();
    for binding in &policy.bindings {
        let named = crate::methods::find_method(methods, &binding.method)
            .with_context(|| format!("unknown guard method '{}'", binding.method))?;
        ensure!(
            !binding.all.is_empty() && binding.all.len() <= MAX_PREDICATES,
            "guard needs 1 to {MAX_PREDICATES} predicates"
        );
        // Validate every binding, exactly as `snapshot` does, so one malformed
        // entry is reported even when this task's method is not the one named.
        let subtask = match (binding.transition, &binding.subtask) {
            (Transition::Complete | Transition::Add, None) => None,
            (Transition::Advance, Some(name)) => Some(
                named
                    .subtasks
                    .iter()
                    .position(|s| &s.name == name)
                    .with_context(|| {
                        format!("unknown guard subtask '{name}' on '{}'", binding.method)
                    })?,
            ),
            (Transition::Add, Some(_)) => {
                anyhow::bail!("a method-level 'add' guard cannot name a subtask")
            }
            _ => anyhow::bail!(
                "advance guards require a subtask; completion guards apply to the method"
            ),
        };
        ensure!(
            keys.insert((&binding.method, binding.transition, subtask)),
            "duplicate guard binding"
        );
        if binding.transition != Transition::Add {
            continue;
        }
        let applies = method == Some(binding.method.as_str());
        let mut seen = BTreeSet::new();
        for predicate in &binding.all {
            let Predicate::ContractVersion { version } = predicate else {
                anyhow::bail!(
                    "sensor.fresh_pass cannot guard 'add': the task has no evidence yet; use config.contract_version"
                );
            };
            crate::config::validate_contract_version(version).with_context(|| {
                format!("guard predicate config.contract_version in '{POLICY}'")
            })?;
            ensure!(seen.insert(version), "duplicate guard version '{version}'");
            if !applies {
                continue;
            }
            let (verdict, reason) = evaluate_contract_version(version, observed.as_deref());
            decisions.push(ContractVersionDecision {
                expected: version.clone(),
                observed: observed.clone(),
                enforce,
                verdict,
                reason,
            });
        }
    }
    Ok(AddGuardFacts {
        policy_fingerprint: Some(crate::fingerprint::config_digest(Some(&bytes))),
        contract_version: observed,
        decisions,
    })
}

/// The `add` gate every `task add` path shares: observe, report advisory rows,
/// then refuse an enforced violation. Returns the facts the insert transaction
/// compares across the write.
pub(super) fn evaluate_add(
    root: &Path,
    method: Option<&str>,
    methods: &[Method],
    cfg: &crate::config::Config,
) -> Result<AddGuardFacts> {
    let facts = add_facts(root, method, methods, cfg)?;
    print_add_advisory(&facts.decisions);
    ensure_add_allowed(&facts)?;
    Ok(facts)
}

fn evaluate_contract_version(
    expected: &str,
    observed: Option<&str>,
) -> (TaskGuardVerdict, &'static str) {
    match observed {
        None => (TaskGuardVerdict::Unknown, "contract_version_unavailable"),
        Some(version) if version == expected => {
            (TaskGuardVerdict::Satisfied, "contract_version_match")
        }
        Some(_) => (TaskGuardVerdict::Rejected, "contract_version_mismatch"),
    }
}

/// Refuses an enforced, non-satisfied `add` decision, naming every violation in
/// declaration order. Advisory mode reports through [`print_add_advisory`].
pub(super) fn ensure_add_allowed(facts: &AddGuardFacts) -> Result<()> {
    let violations: Vec<String> = facts
        .decisions
        .iter()
        .filter(|decision| decision.enforce && decision.verdict != TaskGuardVerdict::Satisfied)
        .map(|decision| {
            let verdict = match decision.verdict {
                TaskGuardVerdict::Rejected => "rejected",
                TaskGuardVerdict::Unknown => "unknown",
                TaskGuardVerdict::Satisfied => return String::new(),
            };
            let observed = decision.observed.as_deref().unwrap_or("unset");
            format!(
                "config.contract_version {verdict} ({}) — required {}, declared {observed}",
                decision.reason, decision.expected
            )
        })
        .collect();
    if violations.is_empty() {
        return Ok(());
    }
    anyhow::bail!(
        "task add refused by {POLICY}: {}. Declare the required contract_version in do-harness.toml, or remove the method that requires it.",
        violations.join("; ")
    )
}

pub(super) fn print_add_advisory(decisions: &[ContractVersionDecision]) {
    for decision in decisions.iter().filter(|decision| !decision.enforce) {
        eprintln!(
            "guard advisory config.contract_version {} required {} declared {} ({})",
            match decision.verdict {
                TaskGuardVerdict::Satisfied => "Satisfied",
                TaskGuardVerdict::Rejected => "Rejected",
                TaskGuardVerdict::Unknown => "Unknown",
            },
            decision.expected,
            decision.observed.as_deref().unwrap_or("unset"),
            decision.reason
        );
    }
}

pub(super) fn print_advisory(decisions: &[TaskGuardDecision]) {
    for decision in decisions.iter().filter(|decision| !decision.enforce) {
        eprintln!(
            "guard advisory sensor.fresh_pass {} {:?} ({})",
            decision.sensor, decision.verdict, decision.reason
        );
    }
}
