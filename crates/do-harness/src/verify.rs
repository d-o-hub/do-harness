//! `do-harness verify`: sensor execution, beat recording, and evidence.

use std::path::Path;

use crate::baselines::{Baselines, BlessOutcome};
use crate::config::SensorSeverity;
use crate::output;
use crate::sensors::VerifyOpts;
use crate::{CliError, config, evidence, report, sensors, telemetry};

mod evidence_write;

use evidence_write::{evidence_destination, to_i64, write_evidence};

/// Marker exported by managed git hooks (`hook install`); see
/// `hook_script::EXEC_VERIFY`.
const HOOK_MARKER: &str = "DO_HARNESS_HOOK";

/// Whether the unscoped-record advisory should be printed.
///
/// A hook-driven `--record` has no task context — a git hook runs outside any
/// task — so its beats land in the global namespace by design and the
/// `--task` advice would be unactionable noise. Manual and agent runs keep the
/// advisory so the scoping hint is not silently lost.
fn warn_unscoped_record(
    record: bool,
    scope: &telemetry::BeatScope,
    explicit_global: bool,
    hook_marker: Option<&std::ffi::OsStr>,
) -> bool {
    record && scope == &telemetry::BeatScope::Global && !explicit_global && hook_marker.is_none()
}

/// Whether the run measured nothing because every selected sensor was
/// unrunnable (its program could not be spawned).
fn all_unrunnable(report: &report::VerifyReport) -> bool {
    !report.unrunnable.is_empty() && report.unrunnable.len() == report.sensors.len()
}

/// The exit-2 error for a run in which no sensor could start: a config error,
/// not a red gate.
fn unrunnable_error(report: &report::VerifyReport) -> CliError {
    CliError::Usage(anyhow::anyhow!(
        "no sensor could run: {} unrunnable ({})",
        report.unrunnable.len(),
        report.unrunnable.join(", ")
    ))
}

/// Runs the `verify` subcommand: sensors, optional beat recording, report.
#[allow(clippy::too_many_lines)]
pub(crate) async fn run(root: &Path, mut opts: VerifyOpts) -> std::result::Result<(), CliError> {
    let started_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let (mut cfg, config_bytes) = config::load_raw(root, opts.config.as_deref())
        .await
        .map_err(CliError::Usage)?;
    let scenario_mapping = crate::scenarios::configure(root, &mut cfg, opts.set.as_deref())
        .map_err(CliError::Usage)?;
    let beat_scope = telemetry::resolve_scope(root, opts.raw_task.as_deref(), opts.global);
    if opts.task.is_none() {
        opts.task = beat_scope.task_id();
    }
    opts.scope_key = Some(beat_scope.key());
    if warn_unscoped_record(
        opts.record,
        &beat_scope,
        opts.global,
        std::env::var_os(HOOK_MARKER).as_deref(),
    ) {
        output::err(
            "warning: verify --record without --task records beats in the global namespace; \
             pass --task <id> to scope them to a task",
        );
    }
    if opts.bless && !opts.record {
        return Err(CliError::Usage(anyhow::anyhow!(
            "--bless requires --record (a bless writes state)"
        )));
    }
    if opts.unchanged == sensors::UnchangedMode::Skip && !opts.record {
        return Err(CliError::Usage(anyhow::anyhow!(
            "--unchanged=skip requires --record (reuse reads recorded beats)"
        )));
    }
    if opts.bless && opts.dry_run {
        return Err(CliError::Usage(anyhow::anyhow!(
            "--bless cannot be combined with --dry-run (a bless writes state)"
        )));
    }
    let selection = sensors::resolve_selection(&cfg, root, &opts).map_err(CliError::Usage)?;
    if let Some(error) = &selection.discovery_error {
        output::err(format!(
            "warning: change discovery failed ({error}); selecting every candidate sensor"
        ));
    }

    // A binary compiled from another commit reports a verdict about another
    // tree, and mtime cannot see branch identity (a checkout leaves every source
    // older than the last build). Say so before any sensor runs, on the hook
    // path as well as the manual one. The comparison is reserved for a harness
    // source checkout: a release binary's build commit can never equal a
    // consumer workspace's HEAD, so there the warning would fire on every run
    // with unactionable rebuild advice (#810).
    if crate::binary::build_stamp_warning_allowed(opts.quiet)
        && crate::binary::is_harness_source_tree(root)
    {
        if let Some(warning) = crate::binary::build_stamp_warning(
            crate::version::VersionInfo::current().commit,
            crate::binary::head_commit(root).as_deref(),
        ) {
            output::err(format!("warning: {warning}"));
        }
    }

    // Simulate is a pre-flight, not a run: nothing below this point may write
    // state, read beats, or spawn a sensor. JUnit is rejected because a plan is
    // not a test report and an empty suite would read as a pass in CI.
    if opts.simulate {
        if opts.format == crate::report::VerifyFormat::Junit {
            return Err(CliError::Usage(anyhow::anyhow!(
                "--simulate cannot be combined with --format junit (a plan is not a test report)"
            )));
        }
        let plan = crate::simulate::plan(root, &cfg, &selection, opts.set.as_deref());
        crate::simulate::print(&plan, opts.format).map_err(CliError::Verify)?;
        return Ok(());
    }

    // Publish the in-flight marker before any sensor runs so `status` can
    // distinguish "running now" from "never run". Concurrent runs share it;
    // the evidence write lock already serializes their artifacts.
    // A dry run writes nothing, including the marker.
    let _running = if opts.dry_run {
        None
    } else {
        evidence_destination(root, &opts)
            .as_deref()
            .map(|path| evidence::running::RunningGuard::begin(root, path, opts.set.as_deref()))
            .transpose()
            .map_err(CliError::Usage)?
    };
    opts.baselines = Baselines::load(root).await.map_err(CliError::Usage)?;

    // Pre-execution input digests detect mid-run input mutations.
    let pre_digests: std::collections::BTreeMap<String, String> =
        crate::provenance::InputManifest::capture(
            root,
            &selection.specs,
            config_bytes.as_deref(),
            Some(&selection.changes),
        )
        .sensors
        .into_iter()
        .filter_map(|(name, digest)| digest.map(|d| (name, d)))
        .collect();
    if opts.record && !opts.dry_run {
        let struck = telemetry::struck_sensors(root, &cfg.sensor_names(), &beat_scope.key())
            .await
            .map_err(CliError::Usage)?;
        for name in struck {
            let severity = cfg
                .effective_sensors()
                .iter()
                .find(|spec| spec.name == name)
                .map(config::SensorSpec::effective_severity);
            if severity == Some(SensorSeverity::Warn) {
                opts.quarantined.push(name);
            } else {
                opts.blocked.push(name);
            }
        }
        prepare_reuse(root, &cfg, &pre_digests, &beat_scope, &mut opts, &selection).await?;
    } else {
        opts.pre_digests = pre_digests.clone();
    }

    match sensors::verify_selection(&cfg, root, &opts, &selection) {
        Ok(mut report) => {
            let skipped: Vec<String> = opts
                .blocked
                .iter()
                .chain(&opts.quarantined)
                .cloned()
                .collect();
            // Compare pre/post input identities immediately after the sensors:
            // a change here (source modified by a sensor or concurrent writer)
            // invalidates the evidence; the blessed baseline file is itself
            // part of the digest being compared.
            let post = crate::provenance::InputManifest::capture(
                root,
                &selection.specs,
                config_bytes.as_deref(),
                Some(&selection.changes),
            );
            // Name the sensors whose inputs moved. The bare phrase told an
            // operator that *something* changed mid-run while the evidence held
            // the digest maps that say *what*; a red gate that cannot be acted
            // on sends them looking for a mutation they may not have made.
            let invalidated: Vec<&str> = selection
                .specs
                .iter()
                .filter(|spec| {
                    !opts.blocked.contains(&spec.name)
                        && !opts.quarantined.contains(&spec.name)
                        && pre_digests.get(&spec.name).is_some_and(|before| {
                            post.sensors.get(&spec.name).and_then(Option::as_ref) != Some(before)
                        })
                })
                .map(|spec| spec.name.as_str())
                .collect();
            let invalidated_reason = (!invalidated.is_empty())
                .then(|| format!("inputs_changed_during_run: {}", invalidated.join(", ")));

            if opts.record && !opts.dry_run {
                telemetry::record_verify(
                    root,
                    &report,
                    &skipped,
                    &beat_scope,
                    &cfg,
                    config_bytes.as_deref(),
                    &opts.pre_digests,
                    Some(&selection.changes),
                )
                .await
                .map_err(CliError::Usage)?;
            }
            if opts.bless && !opts.dry_run {
                bless_baselines(root, &report, &opts).await?;
            }

            // Scenario disposition is computed before anything is printed: an
            // enforced mapping that did not demonstrate its branches must not
            // produce a green report that the artifact then contradicts.
            let scenario = scenario_mapping
                .as_ref()
                .map(|mapping| mapping.evaluate(root, &report));
            if scenario
                .as_ref()
                .is_some_and(crate::scenarios::ScenarioDisposition::blocks)
            {
                report.ok = false;
            }
            let scenario_rows = scenario
                .as_ref()
                .map(|disposition| disposition.results.clone())
                .unwrap_or_default();

            match opts.format {
                crate::report::VerifyFormat::Junit => {
                    crate::junit::print_junit(&report);
                }
                format => {
                    report::print_report(&report, format.into(), opts.quiet, &scenario_rows)
                        .map_err(CliError::Verify)?;
                }
            }

            if !opts.dry_run {
                write_evidence(
                    root,
                    &cfg,
                    config_bytes.as_deref(),
                    &report,
                    &opts,
                    started_at,
                    &selection,
                    invalidated_reason.as_deref(),
                    scenario.as_ref(),
                )?;
            }

            if let Some(reason) = invalidated_reason {
                return Err(CliError::Verify(anyhow::anyhow!(
                    "evidence invalidated during run ({reason})"
                )));
            }

            if opts.dry_run {
                Err(CliError::Verify(anyhow::anyhow!(
                    "dry run: {} sensor(s) planned, 0 executed",
                    report.sensors.len()
                )))
            } else if report.ok {
                Ok(())
            } else if report.failed.is_empty()
                && scenario
                    .as_ref()
                    .is_some_and(crate::scenarios::ScenarioDisposition::blocks)
            {
                Err(CliError::Verify(anyhow::anyhow!(
                    "scenario check(s) failed: {}",
                    scenario
                        .as_ref()
                        .map(crate::scenarios::ScenarioDisposition::blocking)
                        .unwrap_or_default()
                        .join(", ")
                )))
            } else if all_unrunnable(&report) {
                Err(unrunnable_error(&report))
            } else {
                Err(CliError::Verify(anyhow::anyhow!(
                    "{} sensor(s) failed",
                    report.failed.len()
                )))
            }
        }
        Err(err) => Err(CliError::Usage(err)),
    }
}

/// Resolves which selected sensors may reuse a recorded passing beat.
///
/// Only `--record` runs consult the cache. For every selected sensor that is
/// neither blocked nor quarantined, the declared-input identity is computed
/// *before* anything executes and stored in `pre_digests` so the recorder can
/// reject a digest whose inputs changed while the sensor ran. Unless `--bless`
/// (which needs current observations) or `--unchanged=run` (the forcing path)
/// is set, the latest beat in the same scope decides eligibility:
/// the newest beat must be `ok`, exit 0, with an identical stored digest — a
/// later failed or warned beat always shadows an earlier pass. Eligible beats
/// are reused under `--unchanged=skip` and reported as an advisory otherwise.
///
/// # Errors
///
/// Returns an error when selection resolution or the state database fails.
async fn prepare_reuse(
    root: &Path,
    _cfg: &config::Config,
    pre_digests: &std::collections::BTreeMap<String, String>,
    scope: &telemetry::BeatScope,
    opts: &mut VerifyOpts,
    selection: &sensors::ResolvedSelection<'_>,
) -> std::result::Result<(), CliError> {
    let lookup = !opts.bless && opts.unchanged != sensors::UnchangedMode::Run;
    // Opened on first need: a run whose sensors declare no `inputs` never
    // consults the cache and must not pay for a state-database connection.
    let mut conn: Option<do_harness_db::Connection> = None;
    for spec in &selection.specs {
        if opts.blocked.contains(&spec.name) || opts.quarantined.contains(&spec.name) {
            continue;
        }
        let Some(digest) = pre_digests.get(&spec.name).cloned() else {
            continue;
        };
        if lookup && !spec.inputs.is_empty() {
            let db = match conn.take() {
                Some(db) => db,
                None => do_harness_db::connect_and_migrate(root)
                    .await
                    .map_err(|e| CliError::Usage(e.into()))?,
            };
            let latest = do_harness_db::latest_sensor_beat(&db, &spec.name, &scope.key())
                .await
                .map_err(|e| CliError::Usage(e.into()))?;
            if let Some(latest) = latest {
                let eligible = latest.status.is_ok()
                    && latest.exit_code == Some(0)
                    && latest.input_digest.as_deref() == Some(digest.as_str());
                if eligible {
                    if opts.unchanged == sensors::UnchangedMode::Skip {
                        opts.reused.insert(spec.name.clone(), latest.id);
                    } else {
                        output::err(format!(
                            "warning: {}: unchanged inputs; would reuse beat {} with --unchanged=skip",
                            spec.name, latest.id
                        ));
                    }
                }
            }
            conn = Some(db);
        }
        opts.pre_digests.insert(spec.name.clone(), digest);
    }
    Ok(())
}

/// Applies `--bless` to the run's observed findings counts: initializes or
/// lowers blessed baselines (never raises), writes the committed file, and
/// appends an audit record to the state database.
async fn bless_baselines(
    root: &Path,
    report: &report::VerifyReport,
    opts: &VerifyOpts,
) -> std::result::Result<(), CliError> {
    let approver =
        crate::approver::resolve(opts.approver.as_deref(), root).map_err(CliError::Usage)?;
    let observed: Vec<(String, u64)> = report
        .sensors
        .iter()
        .filter_map(|sensor| {
            sensor
                .findings
                .map(|findings| (sensor.name.clone(), findings))
        })
        .collect();
    if observed.is_empty() {
        output::err("warning: --bless found no FINDINGS markers; baselines unchanged");
        return Ok(());
    }
    let mut baselines = opts.baselines.clone();
    let mut changed = false;
    let conn = do_harness_db::connect_and_migrate(root)
        .await
        .map_err(|e| CliError::Usage(e.into()))?;
    let now = do_harness_db::unix_now();
    for (name, count) in &observed {
        match baselines.bless(name, *count) {
            BlessOutcome::Initialized(to) => {
                changed = true;
                do_harness_db::insert_sensor_bless(&conn, name, to_i64(to), None, &approver, now)
                    .await
                    .map_err(|e| CliError::Usage(e.into()))?;
                output::err("{name}: baseline initialized at {to}");
            }
            BlessOutcome::Lowered { from, to } => {
                changed = true;
                do_harness_db::insert_sensor_bless(
                    &conn,
                    name,
                    to_i64(to),
                    Some(to_i64(from)),
                    &approver,
                    now,
                )
                .await
                .map_err(|e| CliError::Usage(e.into()))?;
                output::err("{name}: baseline lowered {from} -> {to}");
            }
            BlessOutcome::Unchanged(baseline) => {
                output::err(format!("{name}: baseline unchanged at {baseline}"));
            }
            BlessOutcome::Refused { baseline, observed } => {
                output::err(format!(
                    "warning: {name}: observed {observed} exceeds baseline {baseline}; \
                     a bless never raises a baseline"
                ));
            }
        }
    }
    if changed {
        baselines.save(root).await.map_err(CliError::Usage)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::warn_unscoped_record;
    use crate::telemetry::BeatScope;
    use std::ffi::OsStr;

    #[test]
    fn hook_runs_skip_the_unscoped_record_advisory() {
        let marker = Some(OsStr::new("1"));
        let global = BeatScope::Global;
        let branch = BeatScope::Branch("main".to_string());
        let task = BeatScope::Task(42);

        // Global fallback without explicit flag warns outside hooks:
        assert!(warn_unscoped_record(true, &global, false, None));
        // Suppressed under git hook:
        assert!(!warn_unscoped_record(true, &global, false, marker));
        // Explicit global flag suppresses warning:
        assert!(!warn_unscoped_record(true, &global, true, None));
        // Scoped runs (branch or task) never warn:
        assert!(!warn_unscoped_record(true, &branch, false, None));
        assert!(!warn_unscoped_record(true, &task, false, None));
        // Record disabled never warns:
        assert!(!warn_unscoped_record(false, &global, false, None));
    }
}
