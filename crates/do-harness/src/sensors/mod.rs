//! Computational sensor runner for `do-harness verify`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::{Result, anyhow};
use clap::ValueEnum;

use crate::config::{Config, SensorSpec};
use crate::report::{SensorResult, VerifyReport};

/// Builds the clear command hint for a sensor error signature, optionally scoped.
fn clear_cmd_hint(sensor_name: &str, scope: Option<&str>) -> String {
    match scope {
        Some(s) if !s.is_empty() => {
            format!("do-harness errors clear --sensor sensor:{sensor_name} --scope {s}")
        }
        _ => format!("do-harness errors clear --sensor sensor:{sensor_name}"),
    }
}

/// Builds the halted-by-policy result for a sensor the fail-fast guard
/// refuses to execute (ok=false, no exit code, zero duration).
pub(crate) fn sensor_blocked(spec: &SensorSpec, scope: Option<&str>) -> SensorResult {
    use crate::telemetry::FAIL_FAST_STRIKES;
    let clear_cmd = clear_cmd_hint(&spec.name, scope);
    let mut result = exec::sensor_result(
        spec,
        false,
        None,
        0,
        format!(
            "halted: sensor '{}' has failed {} consecutive times; resolve the underlying issue, then run `{}` before re-running",
            spec.name, FAIL_FAST_STRIKES, clear_cmd
        ),
    );
    result.execution = crate::report::Execution::NotRun;
    result
}

/// Builds the quarantined result for a warn-severity sensor that has warned
/// [`crate::telemetry::FAIL_FAST_STRIKES`] consecutive times: the sensor is
/// skipped with an advisory verdict instead of halting the run.
pub(crate) fn sensor_quarantined(spec: &SensorSpec, scope: Option<&str>) -> SensorResult {
    use crate::telemetry::FAIL_FAST_STRIKES;
    let clear_cmd = clear_cmd_hint(&spec.name, scope);
    let mut result = exec::sensor_result(
        spec,
        false,
        None,
        0,
        format!(
            "quarantined: sensor '{}' has warned {} consecutive times; resolve the finding or run `{}` to re-enable it",
            spec.name, FAIL_FAST_STRIKES, clear_cmd
        ),
    );
    result.allow_failure = true;
    result.warned = true;
    result.execution = crate::report::Execution::NotRun;
    result
}

/// Builds the plan-only result for a sensor a `--dry-run` will not spawn:
/// no exit code, no duration, and `Execution::Planned`.
pub(crate) fn sensor_planned(spec: &SensorSpec) -> SensorResult {
    SensorResult {
        details: crate::report::ExecutionDetails::default(),
        name: spec.name.clone(),
        ok: false,
        exit_code: None,
        duration_ms: 0,
        severity: spec.effective_severity(),
        allow_failure: false,
        warned: false,
        fix: None,
        findings: None,
        baseline: None,
        execution: crate::report::Execution::Planned,
        reused_beat_id: None,
        output: String::new(),
    }
}

/// Builds the reused-verdict result for a sensor whose declared inputs are
/// unchanged since a recorded passing beat: the beat is the evidence, so the
/// result carries no exit code or duration and never masquerades as a fresh
/// process exit.
pub(crate) fn sensor_reused(spec: &SensorSpec, beat_id: i64) -> SensorResult {
    SensorResult {
        fix: None,
        name: spec.name.clone(),
        ok: true,
        exit_code: None,
        duration_ms: 0,
        severity: spec.effective_severity(),
        allow_failure: spec.effective_severity() == crate::config::SensorSeverity::Warn,
        warned: false,
        findings: None,
        baseline: None,
        execution: crate::report::Execution::Reused,
        details: crate::report::ExecutionDetails::default(),
        reused_beat_id: Some(beat_id),
        output: "unchanged inputs; reused recorded passing beat".to_owned(),
    }
}

/// How `verify` treats sensors whose declared inputs are unchanged since a
/// recorded passing beat.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UnchangedMode {
    /// Execute the sensor, but print an advisory when a recorded pass is
    /// eligible for reuse (the conservative default: evidence stays fresh).
    #[default]
    Warn,
    /// Reuse the eligible recorded pass without executing the sensor.
    Skip,
    /// Execute unconditionally; no reuse lookup at all.
    Run,
}

/// Options controlling a verify run.
///
/// Each boolean maps 1:1 to an independent CLI flag (`--fail-fast`,
/// `--changed`, `--record`, `--strict`); they are not a state machine, so
/// the struct keeps one field per flag.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default)]
pub struct VerifyOpts {
    /// Halt at the first failing sensor.
    pub fail_fast: bool,
    /// Plan the selected sensors without spawning them or writing state.
    pub dry_run: bool,
    /// Print the execution plan as JSON and exit; nothing runs, nothing is
    /// written. Distinct from `dry_run`, which plans a *run* and reports it as
    /// an unsuccessful run because no evidence was produced.
    pub simulate: bool,
    /// Restrict execution to this development signal set; empty = all.
    pub set: Option<String>,
    /// Restrict execution to sensors applicable to the working-tree change.
    pub changed: bool,
    /// Restrict execution to sensors applicable to the committed range
    /// `merge-base(<ref>, HEAD)..HEAD`.
    pub since: Option<String>,
    /// Restrict execution to these sensor names; empty = all.
    pub only: Vec<String>,
    /// Exclude these sensor names from execution.
    pub exclude: Vec<String>,
    /// Maximum sensors in flight; `None` falls back to `jobs` in
    /// `do-harness.toml`, then to sequential execution.
    pub jobs: Option<usize>,
    /// Workstream scope key for this run (e.g. `task:<id>`, `branch:<name>`, `global`).
    pub scope_key: Option<String>,
    /// Sensor names halted by the fail-fast policy (not executed).
    pub blocked: Vec<String>,
    /// Warn-severity sensor names skipped after repeated warnings
    /// (quarantined; not executed, advisory verdict).
    pub quarantined: Vec<String>,
    /// Blessed findings ratchet baselines keyed by sensor name.
    pub baselines: crate::baselines::Baselines,
    /// Persist sensor beats to the state database.
    pub record: bool,
    /// Task id scoping persisted beats when `record` is set.
    pub task: Option<i64>,
    /// Raw task argument passed to `--task` (ID or `global`).
    pub raw_task: Option<String>,
    /// Record unscoped beats into the global namespace.
    pub global: bool,
    /// Evidence artifact path; relative paths resolve against the root.
    pub evidence: Option<PathBuf>,
    /// Fail the run when the evidence artifact is not strictly clean.
    pub strict: bool,
    /// Write blessed baselines after the run (requires `record`).
    pub bless: bool,
    /// Approver identity recorded with `bless`.
    pub approver: Option<String>,
    /// Report output format (`text` | `json` | `junit`).
    pub format: crate::report::VerifyFormat,
    /// Suppress PASS/WARN verdict lines and the success footer.
    pub quiet: bool,
    /// Default evidence artifact path; `evidence` wins when both are set.
    pub output: Option<PathBuf>,
    /// Explicit config file override.
    pub config: Option<PathBuf>,
    /// How to treat sensors whose declared inputs are unchanged.
    pub unchanged: UnchangedMode,
    /// Pre-execution input identity per selected sensor, computed before any
    /// sensor runs so a changed input during execution invalidates the cache
    /// entry instead of persisting a stale digest.
    pub pre_digests: std::collections::BTreeMap<String, String>,
    /// Sensors reused from recorded passing beats (`--unchanged=skip`):
    /// sensor name to reused beat id.
    pub reused: std::collections::BTreeMap<String, i64>,
}

/// Runs the selected sensors from `root` and returns the aggregate report.
///
/// `--set` selects the candidate signal set; `--changed` keeps only the
/// applicable sensors; `--only` narrows within them and `--exclude` removes
/// from them.
///
/// # Errors
///
/// Returns an error when a name in `only` does not match any configured
/// sensor, when a name in `only` is outside the selected signal set, or when
/// the requested signal set is unknown or unconfigured.
pub fn verify(cfg: &Config, root: &Path, opts: &VerifyOpts) -> Result<VerifyReport> {
    let selection = resolve_selection(cfg, root, opts)?;
    verify_selection(cfg, root, opts, &selection)
}

/// Runs the selected sensors given a pre-resolved selection.
///
/// # Errors
///
/// Returns an error if parallel execution fails.
pub fn verify_selection<'a>(
    cfg: &'a Config,
    root: &Path,
    opts: &VerifyOpts,
    selection: &ResolvedSelection<'a>,
) -> Result<VerifyReport> {
    let signal_set = opts.set.clone();

    // A dry run reports the plan and never spawns a sensor: sensors are
    // arbitrary argv and many mutate what they inspect.
    if opts.dry_run {
        let results: Vec<SensorResult> = selection
            .specs
            .iter()
            .map(|spec| sensor_planned(spec))
            .collect();
        return Ok(VerifyReport {
            ok: false,
            root: root.display().to_string(),
            failed: vec![],
            unrunnable: vec![],
            sensors: results,
            signal_set,
            vacuous: selection.specs.is_empty(),
            empty_reason: empty_selection_reason(cfg, selection),
            selection: selection_report(selection),
        });
    }

    if selection.specs.is_empty() {
        return Ok(VerifyReport {
            ok: true,
            root: root.display().to_string(),
            failed: vec![],
            unrunnable: vec![],
            sensors: vec![],
            signal_set,
            vacuous: selection.specs.is_empty(),
            empty_reason: empty_selection_reason(cfg, selection),
            selection: selection_report(selection),
        });
    }

    let jobs = parallel::effective_jobs(cfg.jobs, opts.jobs)?;
    let cancel = AtomicBool::new(false);
    let mut results =
        parallel::run_parallel(selection.specs.clone(), root, opts, jobs, &cancel, &cfg.env);

    // `--strict` promotes advisory failures to hard failures, except in the
    // fast `feedback` loop where warn severity stays advisory by contract.
    let promote = opts.strict && opts.set.as_deref() != Some("feedback");
    if promote {
        for result in &mut results {
            if !result.ok {
                result.allow_failure = false;
            }
        }
    }

    let failed: Vec<String> = results
        .iter()
        .filter(|r| !r.ok && !r.allow_failure)
        .map(|r| r.name.clone())
        .collect();
    let unrunnable: Vec<String> = results
        .iter()
        .filter(|r| r.unrunnable())
        .map(|r| r.name.clone())
        .collect();
    Ok(VerifyReport {
        ok: failed.is_empty(),
        root: root.display().to_string(),
        failed,
        unrunnable,
        sensors: results,
        signal_set,
        vacuous: false,
        empty_reason: None,
        selection: selection_report(selection),
    })
}

/// Why a change-filtered selection that picked no sensor is intentional, when
/// it is: every changed path is a declared generated artifact. Only an
/// intentionally empty run carries a reason; a plain coverage gap stays
/// `None` (plain VACUOUS).
fn empty_selection_reason(cfg: &Config, selection: &ResolvedSelection<'_>) -> Option<String> {
    crate::applicability::generated_empty_reason(&cfg.generated_paths, &selection.changes)
        .map(str::to_owned)
}

/// Selection input for the report; `None` when no change filtering ran.
fn selection_report(selection: &ResolvedSelection<'_>) -> Option<crate::report::SelectionReport> {
    (selection.changes.mode != crate::changes::SelectionMode::All).then(|| {
        crate::report::SelectionReport::from_changes(
            &selection.changes,
            &selection.selected,
            &selection.skipped,
        )
    })
}

/// A fully resolved verify selection: the specs to execute plus the
/// change-aware reasoning behind them (for evidence and `explain` parity).
#[derive(Debug, Clone)]
pub struct ResolvedSelection<'a> {
    /// Specs to execute, in run order.
    pub specs: Vec<&'a SensorSpec>,
    /// Sensors selected by `--changed` applicability, with reasons.
    pub selected: Vec<crate::applicability::Selected>,
    /// Sensors skipped by `--changed` applicability, with reasons.
    pub skipped: Vec<crate::applicability::Skipped>,
    /// Change input and resolved revisions behind the selection.
    pub changes: crate::changes::ChangeSelection,
    /// Why change discovery failed, when it did; every candidate was kept.
    pub discovery_error: Option<String>,
}

/// The usage error for a failed `@ci` resolution, when one applies.
///
/// An explicit `--since <REF>` that does not resolve keeps the documented
/// fail-closed selection behaviour (every candidate sensor). `@ci` differs: it
/// asks the environment for a base, so a missing variable or an unfetched
/// branch means the run cannot know what applies. Selecting everything would
/// turn a missing base into a green full run, so it exits 2 instead.
fn ci_selection_error(
    since: Option<&str>,
    changes: &crate::changes::ChangeSelection,
) -> Option<anyhow::Error> {
    if !since.is_some_and(crate::changes::is_ci_since) {
        return None;
    }
    changes
        .changed
        .discovery_error
        .as_ref()
        .map(|error| anyhow!("--since @ci: {error}"))
}

/// Resolves the ordered sensor specs a verify run executes.
///
/// `--set` defines the candidate list (in set order); `--changed` keeps only
/// the sensors applicable to the working-tree change (fail-closed: every
/// candidate when discovery fails); `--only` narrows within the applicable
/// list; `--exclude` removes from it. Without `--set` the effective sensor
/// list is used unchanged.
///
/// # Errors
///
/// Returns an error when a name in `only` is unknown, lies outside the
/// selected signal set, or when the requested signal set is unknown.
pub fn resolve_selection<'a>(
    cfg: &'a Config,
    root: &Path,
    opts: &VerifyOpts,
) -> Result<ResolvedSelection<'a>> {
    let sensors = cfg.effective_sensors();

    let effective_only: Vec<String> = opts
        .only
        .iter()
        .flat_map(|s| s.split(','))
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();

    let effective_exclude: Vec<String> = opts
        .exclude
        .iter()
        .flat_map(|s| s.split(','))
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();

    let mut unknown: Vec<&str> = Vec::new();
    for name in effective_only.iter().chain(&effective_exclude) {
        if !sensors.iter().any(|s| &s.name == name) && !unknown.contains(&name.as_str()) {
            unknown.push(name);
        }
    }
    if !unknown.is_empty() {
        let available = cfg.sensor_names().join(", ");
        return Err(anyhow!(
            "unknown sensor(s): {} (available: {available}; run `do-harness list` to see configured sensors)",
            unknown.join(", ")
        ));
    }

    let ordered: Vec<&SensorSpec> = crate::signals::candidate_specs(cfg, opts.set.as_deref())?;
    if let Some(name) = &opts.set {
        let outside: Vec<&str> = effective_only
            .iter()
            .filter(|only| !ordered.iter().any(|spec| &spec.name == *only))
            .map(String::as_str)
            .collect();
        if !outside.is_empty() {
            let members: Vec<&str> = ordered.iter().map(|spec| spec.name.as_str()).collect();
            return Err(anyhow!(
                "sensor(s) {} not in signal set '{name}' (set sensors: {})",
                outside.join(", "),
                members.join(", ")
            ));
        }
    }

    let applicable: Vec<&SensorSpec> = if opts.changed || opts.since.is_some() {
        let changes = crate::changes::discover_selection(root, opts.changed, opts.since.as_deref());
        // `@ci` is a resolution *request*, not a ref: the environment may be
        // absent or the base branch may never have been fetched. Either way
        // the run cannot know which sensors apply, and selecting everything
        // would launder a missing base into a green full run. Explicit refs
        // keep the documented fail-closed-as-selection behaviour.
        if let Some(error) = ci_selection_error(opts.since.as_deref(), &changes) {
            return Err(error);
        }
        if changes.changed.discovery_error.is_none() && changes.changed.files.is_empty() {
            return Err(anyhow!(
                "no change input: pass --since <REF> for committed changes or run verify without change filtering"
            ));
        }
        let discovery_error = changes.changed.discovery_error.clone();
        let selection = crate::applicability::select(&ordered, &changes.changed);
        let names = selection.selected_names();
        let skipped = selection.skipped;
        let specs: Vec<&SensorSpec> = ordered
            .into_iter()
            .filter(|spec| {
                names.contains(&spec.name)
                    && (effective_only.is_empty() || effective_only.contains(&spec.name))
                    && !effective_exclude.contains(&spec.name)
            })
            .collect();
        return Ok(ResolvedSelection {
            specs,
            selected: selection.selected,
            skipped,
            changes,
            discovery_error,
        });
    } else {
        ordered
    };

    let specs: Vec<&SensorSpec> = applicable
        .into_iter()
        .filter(|spec| {
            (effective_only.is_empty() || effective_only.contains(&spec.name))
                && !effective_exclude.contains(&spec.name)
        })
        .collect();
    let selected: Vec<crate::applicability::Selected> = specs
        .iter()
        .map(|spec| crate::applicability::Selected {
            name: spec.name.clone(),
            reason: crate::applicability::UNFILTERED_REASON.to_owned(),
        })
        .collect();
    Ok(ResolvedSelection {
        specs,
        selected,
        skipped: Vec::new(),
        changes: crate::changes::discover_selection(root, false, None),
        discovery_error: None,
    })
}

#[cfg(test)]
mod tests;

mod exec;
mod parallel;
mod process;
mod vacuous;
