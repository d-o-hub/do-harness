//! `do-harness revalidate`: the verification scope an observed change needs.
//!
//! Revalidation is advisory and executes nothing. It maps an observed
//! change — working-tree edits or a committed range — onto the optional
//! requirement-to-scenario mapping and the sensor `when-changed` contract,
//! then reports the affected scenario and sensor identifiers, the
//! invalidation reasons, and the next required checks. Evidence verdicts and
//! freshness stay owned by `verify` and `status`.
//!
//! Scope selection is deterministic and conservative: the same repository
//! state always yields the same report, and a change that no declared input
//! accounts for (while a scenario mapping is configured) requires the full
//! configured sensor set instead of a provably incomplete selection.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use crate::applicability::{Selected, Selection, Skipped};
use crate::report::Format;
use crate::revalidate_input::{RevalidationInput, load_input};
use crate::{CliError, config, scenarios};

/// One scenario the observed change invalidates, with its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AffectedScenario {
    /// Declared requirement identifier.
    pub requirement: String,
    /// Declared scenario identifier.
    pub scenario: String,
    /// Registered sensor that executes the scenario.
    pub sensor: String,
    /// Stable invalidation reason (`mapping-changed`, `requirement-source-changed`,
    /// `sensor-input-changed`, or `full-verification-required`).
    pub reason: String,
}

/// Machine-readable revalidation report (the `--format json` contract).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RevalidationReport {
    /// Requested signal set; `None` means the effective sensor list.
    pub set: Option<String>,
    /// `all` | `working-tree` | `range` | `working-tree+range`.
    pub selection_mode: String,
    /// `--since` ref as requested, when range selection was used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Commit the requested ref resolved to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_sha: Option<String>,
    /// `HEAD` commit the range was compared against.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_sha: Option<String>,
    /// Merge base the range diff started from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_base_sha: Option<String>,
    /// Observed repository-relative changed paths, sorted.
    pub changed_files: Vec<String>,
    /// Why change discovery failed, when it did; scope is fail-closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discovery_error: Option<String>,
    /// `present` when the signal set has a scenario mapping, else `absent`.
    pub scenario_mapping: String,
    /// `selective` when the observed change provably covers its scope,
    /// `full` when the whole configured sensor set must run.
    pub scope: String,
    /// Stable reasons the scope is full, sorted, bounded by the change set.
    pub full_scope_reasons: Vec<String>,
    /// Mapped scenarios the observed change invalidates, in mapping order.
    pub affected_scenarios: Vec<AffectedScenario>,
    /// Sensors the change requires, with reasons, in candidate order.
    pub selected: Vec<Selected>,
    /// Sensors the change does not require, with reasons, in candidate order.
    pub skipped: Vec<Skipped>,
    /// Exact commands that refresh the invalidated scope, in run order.
    pub next_checks: Vec<String>,
    /// Always true: verdicts and freshness stay owned by verify and status.
    pub advisory: bool,
    /// Workspace revision the external input observed, when it carried one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_revision: Option<String>,
}

const REASON_MAPPING: &str = "mapping-changed";
const REASON_SOURCE: &str = "requirement-source-changed";
const REASON_SENSOR: &str = "sensor-input-changed";
const REASON_FULL: &str = "full-verification-required";

/// Builds the revalidation report without executing any sensor.
///
/// # Errors
///
/// Returns a usage error when the requested signal set is unknown or the
/// scenario mapping is invalid.
pub fn revalidate_report(
    root: &Path,
    cfg: &config::Config,
    set: Option<&str>,
    changed: bool,
    since: Option<&str>,
    input: Option<&RevalidationInput>,
) -> std::result::Result<RevalidationReport, anyhow::Error> {
    let mut probed = cfg.clone();
    let mapping = scenarios::configure(root, &mut probed, set)?;
    let candidates: Vec<&config::SensorSpec> = crate::signals::candidate_specs(&probed, set)?;
    let observed = changed || since.is_some() || input.is_some();
    let (selection, changed_files, discovery_error, selection_mode, range) =
        observe(root, &candidates, changed, since, input);
    let full_scope_reasons = scope_reasons(
        mapping.as_ref(),
        &candidates,
        &changed_files,
        observed,
        discovery_error.as_deref(),
    );
    let scope_full = !full_scope_reasons.is_empty();
    let affected_scenarios = match (&mapping, scope_full) {
        (Some(mapping), true) => mapping
            .bindings()
            .into_iter()
            .map(|binding| AffectedScenario {
                requirement: binding.requirement,
                scenario: binding.scenario,
                sensor: binding.sensor,
                reason: REASON_FULL.to_owned(),
            })
            .collect(),
        (Some(mapping), false) => affected(&mapping.bindings(), &candidates, &changed_files),
        (None, _) => Vec::new(),
    };
    let mut next_checks = Vec::new();
    let mut command = String::from("verify");
    if let Some(set) = set {
        command.push_str(" --set ");
        command.push_str(set);
    }
    // One plan, two views: the command and the lists are built from the same
    // decision, so a consumer of either sees the same work (issue #727).
    //
    // - A selective union keeps BOTH git flags: `--since` alone drops the
    //   working tree and `--changed` alone drops the committed range.
    // - A full fallback requires every candidate and skips none, matching the
    //   unfiltered command it emits.
    // - An external event keeps its input-derived lists while its command stays
    //   the conservative unfiltered one, because `verify` cannot replay a change
    //   set the event carried; `selection_mode` names that case.
    let (required, inapplicable) = if scope_full {
        next_checks.push(command);
        (
            candidates
                .iter()
                .map(|spec| Selected {
                    name: spec.name.clone(),
                    reason: REASON_FULL.to_owned(),
                })
                .collect(),
            Vec::new(),
        )
    } else {
        if input.is_none() {
            if let Some(since) = since {
                command.push_str(" --since ");
                command.push_str(since);
            }
            if changed {
                command.push_str(" --changed");
            }
        }
        next_checks.push(command);
        (selection.selected, selection.skipped)
    };
    Ok(RevalidationReport {
        set: set.map(ToOwned::to_owned),
        selection_mode,
        input_revision: input.and_then(|input| input.workspace_revision().map(str::to_owned)),
        since: range.as_ref().map(|r| r.requested.clone()),
        base_sha: range.as_ref().map(|r| r.base_sha.clone()),
        head_sha: range.as_ref().map(|r| r.head_sha.clone()),
        merge_base_sha: range.as_ref().map(|r| r.merge_base_sha.clone()),
        changed_files,
        discovery_error,
        scenario_mapping: if mapping.is_some() {
            "present"
        } else {
            "absent"
        }
        .to_owned(),
        scope: if scope_full { "full" } else { "selective" }.to_owned(),
        full_scope_reasons: full_scope_reasons.into_iter().collect(),
        affected_scenarios,
        selected: required,
        skipped: inapplicable,
        next_checks,
        advisory: true,
    })
}

/// The observed change: the applicability split, the changed paths, why
/// discovery failed when it did, the selection mode, and the resolved range
/// for the committed modes. An external input supplies its own observed
/// paths; git discovery runs only for the repository-observing modes.
fn observe(
    root: &Path,
    candidates: &[&config::SensorSpec],
    changed: bool,
    since: Option<&str>,
    input: Option<&RevalidationInput>,
) -> (
    Selection,
    Vec<String>,
    Option<String>,
    String,
    Option<crate::changes::ResolvedRange>,
) {
    if let Some(input) = input {
        let observed = crate::changes::ChangedFiles {
            files: input
                .changed_paths()
                .iter()
                .map(|path| crate::changes::ChangedFile {
                    path: path.clone(),
                    kind: crate::changes::ChangeKind::Modified,
                })
                .collect(),
            discovery_failed: !input.paths_complete(),
            discovery_error: (!input.paths_complete())
                .then(|| "external event changed-path inventory is incomplete".to_owned()),
        };
        let error = observed.discovery_error.clone();
        let files = input.changed_paths().to_vec();
        return (
            crate::applicability::select(candidates, &observed),
            files,
            error,
            "external-input".to_owned(),
            None,
        );
    }
    let selection_input = crate::changes::discover_selection(root, changed, since);
    let mode = selection_input.mode.as_str().to_owned();
    let range = selection_input.range.clone();
    if changed || since.is_some() {
        let files = selection_input
            .paths()
            .iter()
            .map(ToString::to_string)
            .collect();
        (
            crate::applicability::select(candidates, &selection_input.changed),
            files,
            selection_input.changed.discovery_error.clone(),
            mode,
            range,
        )
    } else {
        let selected = candidates
            .iter()
            .map(|spec| Selected {
                name: spec.name.clone(),
                reason: crate::applicability::UNFILTERED_REASON.to_owned(),
            })
            .collect();
        (
            Selection {
                selected,
                skipped: Vec::new(),
            },
            Vec::new(),
            None,
            mode,
            range,
        )
    }
}

/// Scenarios whose declared inputs the observed change touches, in mapping
/// order, with the most specific deterministic reason.
fn affected(
    bindings: &[scenarios::Binding],
    candidates: &[&config::SensorSpec],
    changed: &[String],
) -> Vec<AffectedScenario> {
    bindings
        .iter()
        .filter_map(|binding| {
            let reason = if changed.iter().any(|path| path == scenarios::MAPPING_PATH) {
                REASON_MAPPING
            } else if changed.iter().any(|path| path == &binding.source) {
                REASON_SOURCE
            } else if changed
                .iter()
                .any(|path| sensor_accounts_for_path(candidates, &binding.sensor, path))
            {
                REASON_SENSOR
            } else {
                return None;
            };
            Some(AffectedScenario {
                requirement: binding.requirement.clone(),
                scenario: binding.scenario.clone(),
                sensor: binding.sensor.clone(),
                reason: reason.to_owned(),
            })
        })
        .collect()
}

/// Stable reasons the observed change requires the full configured set.
fn scope_reasons(
    mapping: Option<&scenarios::Mapping>,
    candidates: &[&config::SensorSpec],
    changed_files: &[String],
    observed: bool,
    discovery_error: Option<&str>,
) -> BTreeSet<String> {
    let mut reasons = BTreeSet::new();
    if discovery_error.is_some() {
        reasons.insert("change discovery failed; full verification required".to_owned());
    } else if !observed {
        reasons.insert("no observed change; full verification required".to_owned());
    } else if let Some(mapping) = mapping {
        let bindings = mapping.bindings();
        let known: BTreeSet<&str> = bindings
            .iter()
            .map(|binding| binding.source.as_str())
            .chain([scenarios::MAPPING_PATH])
            .collect();
        for path in changed_files {
            if !known.contains(path.as_str()) && !sensor_accounts_for(candidates, path) {
                reasons.insert(format!(
                    "unaccounted change '{path}'; full verification required"
                ));
            }
        }
    }
    reasons
}

/// Whether any candidate sensor's `when-changed` contract accounts for a path.
fn sensor_accounts_for(candidates: &[&config::SensorSpec], path: &str) -> bool {
    candidates
        .iter()
        .any(|spec| sensor_accounts_for_path(candidates, &spec.name, path))
}

/// Whether one sensor's `when-changed` contract accounts for a path.
fn sensor_accounts_for_path(candidates: &[&config::SensorSpec], sensor: &str, path: &str) -> bool {
    candidates.iter().any(|spec| {
        spec.name == sensor
            && (spec.when_changed.is_empty()
                || spec.when_changed.iter().any(|pattern| {
                    globset::GlobBuilder::new(pattern)
                        .literal_separator(true)
                        .build()
                        .is_ok_and(|glob| glob.compile_matcher().is_match(path))
                }))
    })
}

/// Runs the `revalidate` subcommand: scope report, no sensor execution.
pub(crate) async fn run(
    root: &Path,
    config_path: Option<&Path>,
    set: Option<String>,
    changed: bool,
    since: Option<String>,
    input: Option<std::path::PathBuf>,
    format: Format,
) -> std::result::Result<(), CliError> {
    let cfg = config::load(root, config_path)
        .await
        .map_err(CliError::Usage)?;
    let input = input.map(|path| load_input(root, &path)).transpose()?;
    let report = revalidate_report(
        root,
        &cfg,
        set.as_deref(),
        changed,
        since.as_deref(),
        input.as_ref(),
    )
    .map_err(CliError::Usage)?;
    match format {
        Format::Text => {
            println!("advisory: verify and status own verdicts and freshness");
            println!("selection: {}", report.selection_mode);
            if let Some(revision) = &report.input_revision {
                println!("input revision: {revision}");
            }
            if let Some(since) = &report.since {
                println!("since: {since}");
            }
            println!("scenario mapping: {}", report.scenario_mapping);
            println!("scope: {}", report.scope);
            for reason in &report.full_scope_reasons {
                println!("  {reason}");
            }
            if report.affected_scenarios.is_empty() {
                println!("affected scenarios: none");
            } else {
                println!("affected scenarios:");
                for scenario in &report.affected_scenarios {
                    println!(
                        "  {} (requirement {}, sensor {}, {})",
                        scenario.scenario, scenario.requirement, scenario.sensor, scenario.reason
                    );
                }
            }
            println!("selected:");
            for sensor in &report.selected {
                println!("  {} ({})", sensor.name, sensor.reason);
            }
            if report.skipped.is_empty() {
                println!("skipped: none");
            } else {
                println!("skipped:");
                for sensor in &report.skipped {
                    println!("  {} ({})", sensor.name, sensor.reason);
                }
            }
            println!("next checks:");
            for check in &report.next_checks {
                println!("  {check}");
            }
        }
        Format::Json => match serde_json::to_writer_pretty(std::io::stdout(), &report) {
            Ok(()) => println!(),
            Err(err) => eprintln!("error: failed to serialize report: {err}"),
        },
    }
    Ok(())
}
