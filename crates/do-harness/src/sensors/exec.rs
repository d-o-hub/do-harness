//! Single-sensor process execution for `do-harness verify`.
//!
//! Every attempt goes through one spawn-and-poll path: the child is spawned
//! with piped stdio, pump threads drain both pipes, and a poll loop watches
//! for exit, timeout expiry, and fail-fast cancellation. A shared cancel flag
//! lets the parallel driver kill in-flight siblings; the flag is never set on
//! sequential non-fail-fast runs, so that path is unaffected.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::baselines::Baselines;
use crate::config::{SensorSeverity, SensorSpec};
use crate::report::SensorResult;

/// Elapsed milliseconds since `start`, saturating at `u64::MAX`.
fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Parses the last `FINDINGS: <n>` marker in captured output, when present.
fn parse_findings(output: &str) -> Option<u64> {
    output.lines().rev().find_map(|line| {
        line.trim_start()
            .strip_prefix("FINDINGS:")
            .and_then(|rest| rest.trim().parse::<u64>().ok())
    })
}

/// Builds a [`SensorResult`] for `spec`, deriving `warned` from a passing run
/// whose output carries a `SKIP:` marker (a tool or runtime was unavailable)
/// and `findings` from the last `FINDINGS: <n>` marker.
pub(crate) fn sensor_result(
    spec: &SensorSpec,
    ok: bool,
    exit_code: Option<i32>,
    duration_ms: u64,
    output: String,
) -> SensorResult {
    let redactor = crate::redaction::Redactor::from_environment(&spec.redact_env);
    let output = redactor.owned_text(output);
    // A `test` sensor that ran zero tests is a failed gate, not a pass
    // (AGENTS.md section 4). The Rust pack gets this from `cargo nextest`; a
    // delegated `test` sensor is caught from the runner's own total summary.
    let vacuous = ok && spec.name == "test" && super::vacuous::zero_test_total(&output);
    let ok = ok && !vacuous;
    let output = if vacuous {
        format!("{output}\nFAIL: the test sensor ran zero tests; a green run would be vacuous")
    } else {
        output
    };
    let severity = spec.effective_severity();
    let warned = ok
        && output
            .lines()
            .any(|line| line.trim_start().starts_with("SKIP:"));
    SensorResult {
        name: spec.name.clone(),
        ok,
        exit_code,
        duration_ms,
        severity,
        allow_failure: severity == SensorSeverity::Warn,
        warned,
        fix: if ok {
            None
        } else {
            spec.fix.as_ref().map(|fix| redactor.text(fix))
        },
        findings: parse_findings(&output),
        baseline: None,
        execution: crate::report::Execution::Ran,
        details: crate::report::ExecutionDetails::default(),
        reused_beat_id: None,
        output,
    }
}

/// Applies the blessed findings ratchet to a completed result.
///
/// With a baseline for the sensor: a count above the baseline is a hard
/// regression (fails even warn-severity sensors), a count within the
/// baseline is advisory, and zero findings change nothing. Without a
/// baseline the exit code and configured severity decide.
fn apply_ratchet(
    mut result: SensorResult,
    spec: &SensorSpec,
    baselines: &Baselines,
) -> SensorResult {
    if result.details.reason.is_some() {
        return result;
    }
    let Some(findings) = result.findings else {
        return result;
    };
    let Some(baseline) = baselines.get(&spec.name) else {
        return result;
    };
    result.baseline = Some(baseline);
    if findings > baseline {
        result.ok = false;
        result.allow_failure = false;
        result.warned = false;
        result.output = format!(
            "{}\nratchet regression: findings {findings} exceed blessed baseline {baseline}",
            result.output
        );
    } else if findings > 0 {
        result.allow_failure = true;
        result.warned = true;
    }
    result
}

/// Environment variables that describe the crate which launched the harness,
/// rather than the sensor being executed.
const LAUNCHER_CRATE_VARS: [&str; 6] = [
    "CARGO_MANIFEST_DIR",
    "CARGO_MANIFEST_PATH",
    "CARGO_CRATE_NAME",
    "CARGO_BIN_NAME",
    "CARGO_PRIMARY_PACKAGE",
    "OUT_DIR",
];

/// Returns whether a key identifies the harness launcher crate.
///
/// Cargo-machete uses CARGO plus the absence of `CARGO_PKG_NAME` to detect
/// Cargo's external-subcommand dispatch. If verify itself was launched by
/// cargo run, the inherited `CARGO_PKG_NAME` makes cargo machete treat its
/// dispatch token (machete) as a directory. Sensors are independent tools,
/// so launcher crate identity must not leak into their environments.
fn is_launcher_crate_var(key: &str) -> bool {
    key.starts_with("CARGO_PKG_") || LAUNCHER_CRATE_VARS.contains(&key)
}

/// Removes launcher crate identity from a sensor command while preserving
/// toolchain and harness contract variables.
fn strip_launcher_crate_env<I>(command: &mut Command, variables: I)
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    for (key, _) in variables {
        if key.to_str().is_some_and(is_launcher_crate_var) {
            command.env_remove(key);
        }
    }
}

/// Spawns the sensor command with piped stdio, reporting a spawn failure as
/// a failed `SensorResult` instead of an error.
///
/// `bash`/`sh` programs are resolved through [`crate::shell`] because a bare
/// `bash` on Windows resolves to the WSL launcher in `System32` rather than Git
/// Bash: with no distribution installed it exits non-zero with an empty
/// diagnostic, so a stock rust-pack sensor (`["bash", "scripts/..."]`) would
/// fail confusingly on every Windows machine. Other programs are spawned as
/// declared.
// The `Err` payload is the finished "spawn failed" verdict, which the caller
// forwards like any other result; boxing it only here would churn every call
// site for a cold path.
#[allow(clippy::result_large_err)]
fn spawn_sensor(
    spec: &SensorSpec,
    root: &Path,
    program: &str,
    rest: &[String],
    start: Instant,
    env: &BTreeMap<String, String>,
) -> Result<Child, SensorResult> {
    let mut command = crate::shell::command(program, rest);
    if let Some(keys) = &spec.environment_allowlist {
        command.env_clear();
        for key in keys {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        crate::spawn_env::redirect_coverage_profile(&mut command);
    }
    for (key, value) in env {
        command.env(key, value);
    }
    crate::shell::configure_process_group(&mut command);
    command
        .stdin(Stdio::null())
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    strip_launcher_crate_env(&mut command, std::env::vars_os());
    command.spawn().map_err(|err| {
        let mut result = sensor_result(
            spec,
            false,
            None,
            elapsed_ms(start),
            format!("failed to spawn {program}: {err}"),
        );
        result.details.reason = Some(crate::report::FailureReason::Spawn);
        result
    })
}

/// Runs one attempt through bounded capture and complete process-group cleanup.
pub(crate) fn run_sensor_attempt(
    spec: &SensorSpec,
    root: &Path,
    cancel: &AtomicBool,
    env: &BTreeMap<String, String>,
) -> SensorResult {
    let start = Instant::now();
    let Some((program, rest)) = spec.argv.split_first() else {
        let mut result = sensor_result(
            spec,
            false,
            None,
            0,
            format!("sensor '{}' has an empty argv", spec.name),
        );
        result.execution = crate::report::Execution::NotRun;
        result.details.reason = Some(crate::report::FailureReason::Spawn);
        return result;
    };
    let child = match spawn_sensor(spec, root, program, rest, start, env) {
        Ok(child) => child,
        Err(result) => return result,
    };
    let redactor = crate::redaction::Redactor::from_environment(&spec.redact_env);
    let captured = super::process::capture(child, spec, cancel, start, &redactor);
    let diagnostic = match captured.details.reason {
        Some(crate::report::FailureReason::Timeout) => match spec.timeout {
            Some(declared) => format!("sensor '{}' timed out after {declared}s", spec.name),
            // Name the default explicitly: the budget is inherited, and the
            // reader needs to know the fix is `timeout = <secs>` in the sensor.
            None => format!(
                "sensor '{}' timed out after {}s (the default budget; declare                  `timeout = <secs>` on the sensor to change it)",
                spec.name,
                crate::config::DEFAULT_SENSOR_TIMEOUT_SECS
            ),
        },
        Some(crate::report::FailureReason::Cancelled) => format!(
            "sensor '{}' cancelled: fail-fast stopped this run",
            spec.name
        ),
        Some(reason) => format!("sensor '{}' process failure: {reason:?}", spec.name),
        None => String::new(),
    };
    let mut result = sensor_result(
        spec,
        captured.details.reason.is_none() && captured.status.is_some_and(|status| status.success()),
        captured.status.and_then(|status| status.code()),
        elapsed_ms(start),
        format!("{}\n{diagnostic}", captured.output),
    );
    result.warned = result.ok && captured.warned;
    result.findings = captured.findings;
    result.details = captured.details;
    result
}

/// Runs a single sensor command from `root`, retrying on transient failures
/// and applying the blessed findings ratchet to the final result.
///
/// A set cancel flag stops further attempts after the attempt in flight.
pub(crate) fn run_sensor(
    spec: &SensorSpec,
    root: &Path,
    cancel: &AtomicBool,
    baselines: &Baselines,
    env: &BTreeMap<String, String>,
) -> SensorResult {
    if let Some(result) = missing_argv_path_result(spec, root) {
        return result;
    }

    let max_retries = spec
        .retry
        .unwrap_or(if spec.transient_exit_codes.is_empty() {
            0
        } else {
            3
        });

    let mut attempts = 0;
    loop {
        let result = run_sensor_attempt(spec, root, cancel, env);
        if result.ok {
            return apply_ratchet(result, spec, baselines);
        }

        if attempts >= max_retries || cancel.load(Ordering::SeqCst) {
            return apply_ratchet(result, spec, baselines);
        }

        if !spec.transient_exit_codes.is_empty() {
            let is_transient = result
                .exit_code
                .is_some_and(|code| spec.transient_exit_codes.contains(&code));
            if !is_transient {
                return apply_ratchet(result, spec, baselines);
            }
        }

        attempts += 1;
        thread::sleep(Duration::from_millis(50));
    }
}

/// Builds the pre-execution failure for a sensor whose `argv` names a path
/// that does not exist.
///
/// The command could still exit 0 (an interpreter that ignores a missing
/// script, a wrapper that swallows the error), so the harness refuses to
/// record a pass over an unmeasured tree. The result is `NotRun` with
/// [`crate::report::FailureReason::Spawn`]: no process was spawned.
fn missing_argv_path_result(spec: &SensorSpec, root: &Path) -> Option<SensorResult> {
    let missing = crate::argv_paths::missing_paths(root, spec);
    if missing.is_empty() {
        return None;
    }
    let mut result = sensor_result(
        spec,
        false,
        None,
        0,
        format!(
            "sensor '{}' argv names missing path(s): {}",
            spec.name,
            missing.join(", ")
        ),
    );
    result.execution = crate::report::Execution::NotRun;
    result.details.reason = Some(crate::report::FailureReason::Spawn);
    Some(result)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::process::Command;

    use super::{is_launcher_crate_var, strip_launcher_crate_env};

    #[test]
    fn recognizes_launcher_crate_identity_without_matching_contract_vars() {
        for key in [
            "CARGO_PKG_NAME",
            "CARGO_PKG_VERSION",
            "CARGO_MANIFEST_DIR",
            "CARGO_MANIFEST_PATH",
            "CARGO_CRATE_NAME",
            "CARGO_BIN_NAME",
            "CARGO_PRIMARY_PACKAGE",
            "OUT_DIR",
        ] {
            assert!(is_launcher_crate_var(key), "expected launcher key: {key}");
        }

        for key in [
            "CARGO",
            "CARGO_HOME",
            "CARGO_PKG",
            "CARGO_PKGX",
            "DO_HARNESS_REQUIRE_TOOLS",
            "PATH",
        ] {
            assert!(
                !is_launcher_crate_var(key),
                "unexpected launcher key: {key}"
            );
        }
    }

    #[test]
    fn strips_launcher_identity_and_preserves_sensor_contract_vars() {
        let mut command = Command::new("true");
        strip_launcher_crate_env(
            &mut command,
            [
                (
                    OsString::from("CARGO_PKG_NAME"),
                    OsString::from("do-harness"),
                ),
                (
                    OsString::from("CARGO_MANIFEST_DIR"),
                    OsString::from("/launcher"),
                ),
                (
                    OsString::from("DO_HARNESS_REQUIRE_TOOLS"),
                    OsString::from("1"),
                ),
                (OsString::from("PATH"), OsString::from("/usr/bin")),
            ],
        );

        let mut removed: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(key, _)| key.to_string_lossy().into_owned())
            .collect();
        removed.sort_unstable();
        assert_eq!(removed, ["CARGO_MANIFEST_DIR", "CARGO_PKG_NAME"]);
    }
}
