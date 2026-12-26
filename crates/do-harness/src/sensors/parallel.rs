//! Bounded parallel sensor execution for `do-harness verify`.
//!
//! Sensors are independent `argv` commands with no shared-state contract, so
//! a run with `jobs > 1` executes each chunk of sensors on scoped worker
//! threads and reassembles results in config order (deterministic text and
//! JSON output). `--fail-fast` kills in-flight siblings through the shared
//! cancel flag and never starts a later chunk once a chunk hard-fails.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;

use super::exec::run_sensor;
use super::{VerifyOpts, sensor_blocked};
use crate::config::SensorSpec;
use crate::output;
use crate::report::SensorResult;

/// Resolves the worker bound: explicit `--jobs` wins, then `jobs` from
/// `do-harness.toml`, then sequential.
///
/// # Errors
///
/// Returns an error when either source requests zero workers.
pub fn effective_jobs(config_jobs: Option<usize>, cli_jobs: Option<usize>) -> Result<usize> {
    let jobs = cli_jobs.or(config_jobs).unwrap_or(1);
    if jobs == 0 {
        anyhow::bail!("jobs must be at least 1 (got 0)");
    }
    Ok(jobs)
}

/// A spec paired with its config-order index so worker threads reassemble
/// results deterministically regardless of finish order.
#[derive(Clone, Copy)]
struct IndexedSpec<'a> {
    index: usize,
    spec: &'a SensorSpec,
}

/// Sorts indexed results back into config order, dropping the indices.
fn into_order(mut indexed: Vec<(usize, SensorResult)>) -> Vec<SensorResult> {
    indexed.sort_by_key(|(index, _)| *index);
    indexed.into_iter().map(|(_, result)| result).collect()
}

/// The verdict a sensor receives before execution, in priority order: a reused
/// beat (which spawns nothing) wins over a blocked/quarantined verdict, which
/// wins over a fresh run. Both execution paths resolve through
/// [`classify_verdict`] so the ordering cannot drift between them.
#[derive(Clone, Copy)]
enum Verdict {
    Reused(i64),
    Blocked,
    Quarantined,
    Run,
}

/// Classifies one sensor's verdict for the current run. The reuse, blocked and
/// quarantined sets are disjoint, so this is a pure priority statement rather
/// than a set-intersection decision.
fn classify_verdict(spec: &SensorSpec, opts: &VerifyOpts) -> Verdict {
    if let Some(beat_id) = opts.reused.get(&spec.name) {
        Verdict::Reused(*beat_id)
    } else if opts.blocked.contains(&spec.name) {
        Verdict::Blocked
    } else if opts.quarantined.contains(&spec.name) {
        Verdict::Quarantined
    } else {
        Verdict::Run
    }
}

/// The not-run result a sensor gets when fail-fast cancelled it before start.
fn cancelled_result(spec: &SensorSpec) -> SensorResult {
    SensorResult {
        fix: None,
        name: spec.name.clone(),
        ok: false,
        exit_code: None,
        duration_ms: 0,
        severity: spec.effective_severity(),
        allow_failure: spec.effective_severity() == crate::config::SensorSeverity::Warn,
        warned: false,
        findings: None,
        baseline: None,
        execution: crate::report::Execution::NotRun,
        details: crate::report::ExecutionDetails {
            reason: Some(crate::report::FailureReason::Cancelled),
            ..crate::report::ExecutionDetails::default()
        },
        reused_beat_id: None,
        output: format!(
            "sensor '{}' cancelled before start: fail-fast stopped this run",
            spec.name
        ),
    }
}

/// Prints the sensor that is about to run.
///
/// Verdicts are printed from the finished report, so a run whose first slow
/// sensor never returns produced no output at all: the pre-push hook sat silent
/// for hours because nothing said which sensor was in flight (#767). One line
/// on stderr per spawn makes that visible immediately and keeps stdout's text
/// report - or its single JSON object - unchanged.
fn announce(spec: &SensorSpec) {
    output::err(format!("RUN  {}", spec.name));
}

/// Runs one chunk of specs on scoped worker threads.
///
/// Each worker checks the shared cancel flag before spawning: with
/// `--fail-fast`, a sibling's hard failure stops later spawns quickly while
/// already-running sensors die through the same flag inside the executor.
fn run_chunk(
    chunk: &[IndexedSpec<'_>],
    root: &Path,
    opts: &VerifyOpts,
    cancel: &AtomicBool,
    env: &std::collections::BTreeMap<String, String>,
) -> Vec<(usize, SensorResult)> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = chunk
            .iter()
            .map(|item| {
                let handle = scope.spawn(|| {
                    // A reused verdict spawns nothing, so fail-fast
                    // cancellation must not rewrite it as `cancelled before
                    // start`; the shared ladder states that priority once for
                    // both the parallel and sequential paths.
                    let result = match classify_verdict(item.spec, opts) {
                        Verdict::Reused(beat_id) => super::sensor_reused(item.spec, beat_id),
                        _ if opts.fail_fast && cancel.load(Ordering::SeqCst) => {
                            cancelled_result(item.spec)
                        }
                        Verdict::Blocked => sensor_blocked(item.spec, opts.scope_key.as_deref()),
                        Verdict::Quarantined => {
                            super::sensor_quarantined(item.spec, opts.scope_key.as_deref())
                        }
                        Verdict::Run => {
                            announce(item.spec);
                            let result = run_sensor(item.spec, root, cancel, &opts.baselines, env);
                            if opts.fail_fast && !result.ok && !result.allow_failure {
                                cancel.store(true, Ordering::SeqCst);
                            }
                            result
                        }
                    };
                    (item.index, result)
                });
                (item, handle)
            })
            .collect();
        handles
            .into_iter()
            .map(|(item, handle)| match handle.join() {
                Ok(pair) => pair,
                Err(_) => (
                    item.index,
                    super::exec::sensor_result(
                        item.spec,
                        false,
                        None,
                        0,
                        format!("sensor '{}' worker panicked", item.spec.name),
                    ),
                ),
            })
            .collect()
    })
}

/// Runs every spec on the calling thread, exactly replicating the historical
/// sequential contract: a blocked sensor and a hard failure both halt the run
/// under `--fail-fast`, and sensors after the halt are not reported.
fn run_sequential(
    specs: Vec<&SensorSpec>,
    root: &Path,
    opts: &VerifyOpts,
    cancel: &AtomicBool,
    env: &std::collections::BTreeMap<String, String>,
) -> Vec<SensorResult> {
    let mut results = Vec::with_capacity(specs.len());
    for spec in specs {
        let result = match classify_verdict(spec, opts) {
            Verdict::Reused(beat_id) => super::sensor_reused(spec, beat_id),
            Verdict::Blocked => sensor_blocked(spec, opts.scope_key.as_deref()),
            Verdict::Quarantined => super::sensor_quarantined(spec, opts.scope_key.as_deref()),
            Verdict::Run => {
                announce(spec);
                run_sensor(spec, root, cancel, &opts.baselines, env)
            }
        };
        let hard_failed = !result.ok && !result.allow_failure;
        results.push(result);
        if hard_failed && opts.fail_fast {
            cancel.store(true, Ordering::SeqCst);
            break;
        }
    }
    results
}

/// Runs the selected specs with at most `jobs` sensors in flight.
///
/// `jobs == 1` keeps the sequential contract verbatim. With `jobs > 1` the
/// first chunk always runs; under `--fail-fast`, a hard failure in a chunk
/// (including a blocked sensor) cancels in-flight siblings and no later
/// chunk starts.
pub fn run_parallel(
    specs: Vec<&SensorSpec>,
    root: &Path,
    opts: &VerifyOpts,
    jobs: usize,
    cancel: &AtomicBool,
    env: &std::collections::BTreeMap<String, String>,
) -> Vec<SensorResult> {
    let bound = jobs.max(1);
    if bound == 1 {
        return run_sequential(specs, root, opts, cancel, env);
    }
    let indexed: Vec<IndexedSpec<'_>> = specs
        .into_iter()
        .enumerate()
        .map(|(index, spec)| IndexedSpec { index, spec })
        .collect();
    let mut results = Vec::with_capacity(indexed.len());
    for chunk in indexed.chunks(bound) {
        if opts.fail_fast && cancel.load(Ordering::SeqCst) {
            break;
        }
        let chunk_results = run_chunk(chunk, root, opts, cancel, env);
        let hard_failed = chunk_results
            .iter()
            .any(|(_, result)| !result.ok && !result.allow_failure);
        results.extend(chunk_results);
        if opts.fail_fast && hard_failed {
            cancel.store(true, Ordering::SeqCst);
            break;
        }
    }
    into_order(results)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::collections::BTreeMap;

    use super::*;
    use crate::config::{Config, HooksConfig};

    fn spec(name: &str, argv: &[&str]) -> SensorSpec {
        SensorSpec {
            kind: None,
            fix: None,
            name: name.to_owned(),
            argv: argv.iter().map(|a| (*a).to_owned()).collect(),
            retry: None,
            timeout_justification: None,
            max_output_bytes: None,
            environment_allowlist: None,
            redact_env: Vec::new(),
            timeout: None,
            severity: None,
            allow_failure: false,
            transient_exit_codes: vec![],
            artifacts: Vec::new(),
            environment_inputs: Vec::new(),
            coverage_inputs: Vec::new(),
            inputs: Vec::new(),
            when_changed: vec![],
        }
    }

    fn config_with(specs: Vec<SensorSpec>) -> Config {
        Config {
            schema_version: crate::config::CONFIG_SCHEMA_VERSION,
            contract_version: None,
            pr: crate::pr::author_policy::PrConfig::default(),
            generated_paths: Vec::new(),
            release: crate::config::ReleaseConfig::default(),
            loc: crate::config::LocConfig::default(),
            guides: crate::config::GuidesConfig::default(),
            eval_plan: crate::config::EvalPlanConfig::default(),
            language: None,
            hooks: HooksConfig {
                pre_commit: vec![],
                pre_push: vec![],
                protected_branches: Vec::new(),
            },
            env: BTreeMap::new(),
            signal_sets: BTreeMap::new(),
            sensors: specs,
            jobs: None,
            repairs: Vec::new(),
        }
    }

    /// Slowest-first sensors still report in config order with jobs > 1.
    #[test]
    fn parallel_preserves_config_order() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = config_with(vec![
            spec("slow", &["sh", "-c", "sleep 0.4"]),
            spec("mid", &["sh", "-c", "sleep 0.2"]),
            spec("fast", &["true"]),
        ]);
        let specs: Vec<&SensorSpec> = cfg.sensors.iter().collect();
        let opts = VerifyOpts {
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let results = run_parallel(specs, dir.path(), &opts, 3, &cancel, &BTreeMap::new());
        let names: Vec<&str> = results.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["slow", "mid", "fast"]);
        assert!(results.iter().all(|r| r.ok));
    }

    /// A hard failure with --fail-fast kills an in-flight sibling quickly.
    #[test]
    fn fail_fast_cancels_inflight_sibling() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = config_with(vec![
            spec("fail", &["false"]),
            spec("sleeper", &["sh", "-c", "sleep 30"]),
        ]);
        let specs: Vec<&SensorSpec> = cfg.sensors.iter().collect();
        let opts = VerifyOpts {
            fail_fast: true,
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let results = run_parallel(specs, dir.path(), &opts, 2, &cancel, &BTreeMap::new());
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].name, "fail");
        assert!(!results[0].ok);
        let sibling = &results[1];
        assert!(!sibling.ok, "cancelled sibling must not pass");
        assert!(
            sibling.duration_ms < 10_000,
            "sibling must die fast, took {}ms",
            sibling.duration_ms
        );
        assert!(
            sibling.output.contains("cancelled"),
            "unexpected output: {}",
            sibling.output
        );
    }

    /// Sensors after a failed chunk never start under --fail-fast.
    #[test]
    fn fail_fast_skips_later_chunks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = config_with(vec![
            spec("fail", &["false"]),
            spec("pass", &["true"]),
            spec("never", &["true"]),
        ]);
        let specs: Vec<&SensorSpec> = cfg.sensors.iter().collect();
        let opts = VerifyOpts {
            fail_fast: true,
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let results = run_parallel(specs, dir.path(), &opts, 2, &cancel, &BTreeMap::new());
        let names: Vec<&str> = results.iter().map(|r| r.name.as_str()).collect();
        // The failed chunk always reports; the later chunk never starts.
        // Whether `pass` ran or lost the spawn race to the cancel flag is
        // timing-dependent and deliberately unasserted.
        assert_eq!(names, vec!["fail", "pass"]);
        assert_eq!(results[0].name, "fail");
        assert!(!results[0].ok);
    }

    /// jobs resolution: CLI wins, then config, then sequential default; zero fails.
    #[test]
    fn jobs_resolution_order() {
        assert_eq!(effective_jobs(None, None).expect("default"), 1);
        assert_eq!(effective_jobs(Some(4), None).expect("config"), 4);
        assert_eq!(effective_jobs(Some(4), Some(2)).expect("cli wins"), 2);
        assert!(effective_jobs(Some(0), None).is_err());
        assert!(effective_jobs(None, Some(0)).is_err());
    }
}
