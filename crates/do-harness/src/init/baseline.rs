//! Baseline execution for `do-harness init`.
//!
//! After generating (or adopting) the development contract, init runs it
//! once and reports the outcome. A green baseline is the only proof that the
//! generated signals actually run; a red baseline is surfaced and makes init
//! exit non-zero rather than claiming a verified workspace. Zero sensors is
//! reported as vacuous, never as meaningful evidence.

use std::path::Path;

use serde::Serialize;

use crate::config::Config;

/// Lines of a failing sensor's output kept for the baseline report.
const FAILURE_TAIL_LINES: usize = 20;

/// Baseline verification outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BaselineState {
    /// Every configured sensor passed.
    Green,
    /// Every configured sensor passed, but a core sensor was omitted because
    /// its tooling is absent. The pass is real for what ran, yet it is not
    /// full evidence: the omitted sensor never executed (AGENTS.md section 4,
    /// "a green sensor that executed zero checks is a failed gate").
    Incomplete,
    /// At least one required sensor failed.
    Red,
    /// The config has no sensors; the pass carries no evidence.
    Vacuous,
}

/// One failing sensor's bounded diagnostic tail.
#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    /// Sensor name.
    pub name: String,
    /// Last lines of captured output.
    pub detail: String,
}

/// Result of running the generated contract once.
#[derive(Debug, Clone, Serialize)]
pub struct Baseline {
    /// Aggregate state.
    pub state: BaselineState,
    /// Number of sensors that passed.
    pub passed: usize,
    /// Core sensors omitted from the generated pack, in pack order.
    pub omitted: Vec<String>,
    /// Names of failing required sensors, in run order.
    pub failed: Vec<String>,
    /// Bounded output tails for the failing sensors.
    pub failures: Vec<Failure>,
}

/// Runs `cfg`'s effective sensors from `root` and summarizes the outcome.
///
/// # Errors
///
/// Returns an error when sensor selection is invalid (unknown `--only`
/// names cannot occur here, but config-level selection errors propagate).
pub fn run(cfg: &Config, root: &Path, omitted_core: &[String]) -> anyhow::Result<Baseline> {
    if cfg.effective_sensors().is_empty() {
        // Zero effective sensors with an omitted core sensor is a tooling gap,
        // not a genuinely empty contract: the pack intended sensors it could
        // not include, so the outcome is INCOMPLETE rather than VACUOUS.
        let state = if omitted_core.is_empty() {
            BaselineState::Vacuous
        } else {
            BaselineState::Incomplete
        };
        return Ok(Baseline {
            state,
            passed: 0,
            omitted: omitted_core.to_vec(),
            failed: Vec::new(),
            failures: Vec::new(),
        });
    }
    let report = crate::sensors::verify(cfg, root, &crate::sensors::VerifyOpts::default())?;
    let failed: Vec<String> = report.failed.clone();
    let failures = report
        .sensors
        .iter()
        .filter(|sensor| !sensor.ok && !sensor.allow_failure)
        .map(|sensor| Failure {
            name: sensor.name.clone(),
            detail: tail(&sensor.output, FAILURE_TAIL_LINES),
        })
        .collect();
    let passed = report.sensors.iter().filter(|sensor| sensor.ok).count();
    Ok(Baseline {
        state: match (report.ok, omitted_core.is_empty()) {
            (false, _) => BaselineState::Red,
            (true, true) => BaselineState::Green,
            (true, false) => BaselineState::Incomplete,
        },
        passed,
        omitted: omitted_core.to_vec(),
        failed,
        failures,
    })
}

/// Returns the last `lines` lines of `text`, trimmed.
fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    /// Builds a config with the given sensors under the generic pack so an
    /// empty list means genuinely zero effective sensors.
    fn config(sensors: Vec<crate::config::SensorSpec>) -> Config {
        Config {
            schema_version: crate::config::CONFIG_SCHEMA_VERSION,
            contract_version: None,
            pr: crate::pr::author_policy::PrConfig::default(),
            generated_paths: Vec::new(),
            release: crate::config::ReleaseConfig::default(),
            loc: crate::config::LocConfig::default(),
            guides: crate::config::GuidesConfig::default(),
            eval_plan: crate::config::EvalPlanConfig::default(),
            language: Some("generic".to_owned()),
            hooks: crate::config::HooksConfig::default(),
            env: std::collections::BTreeMap::new(),
            signal_sets: std::collections::BTreeMap::new(),
            sensors,
            jobs: None,
            repairs: Vec::new(),
        }
    }

    /// Builds a sensor spec running `argv`.
    fn spec(name: &str, argv: &[&str]) -> crate::config::SensorSpec {
        crate::config::SensorSpec {
            kind: None,
            fix: None,
            name: name.to_owned(),
            argv: argv.iter().map(ToString::to_string).collect(),
            retry: None,
            timeout_justification: None,
            max_output_bytes: None,
            environment_allowlist: None,
            redact_env: Vec::new(),
            timeout: None,
            severity: None,
            allow_failure: false,
            transient_exit_codes: Vec::new(),
            artifacts: Vec::new(),
            environment_inputs: Vec::new(),
            coverage_inputs: Vec::new(),
            inputs: Vec::new(),
            when_changed: Vec::new(),
        }
    }

    /// Zero sensors report vacuous, never green.
    #[test]
    fn zero_sensors_is_vacuous() {
        let dir = tempfile::tempdir().unwrap();
        let baseline = run(&config(vec![]), dir.path(), &[]).unwrap();
        assert_eq!(baseline.state, BaselineState::Vacuous);
    }

    /// Passing sensors report green.
    #[test]
    fn passing_sensors_are_green() {
        let dir = tempfile::tempdir().unwrap();
        let baseline = run(&config(vec![spec("ok", &["true"])]), dir.path(), &[]).unwrap();
        assert_eq!(baseline.state, BaselineState::Green);
        assert_eq!(baseline.passed, 1);
        assert_eq!(baseline.failed.len(), 0);
    }

    /// A pack that omitted a core sensor must not report green: the omitted
    /// sensor never ran, so the pass is not full evidence (AGENTS.md section 4).
    #[test]
    fn omitted_core_sensor_is_incomplete_not_green() {
        let dir = tempfile::tempdir().unwrap();
        let baseline = run(
            &config(vec![spec("ok", &["true"])]),
            dir.path(),
            &["test".to_owned()],
        )
        .unwrap();
        assert_eq!(baseline.state, BaselineState::Incomplete);
        assert_eq!(baseline.omitted, vec!["test".to_owned()]);
        assert_eq!(baseline.passed, 1);
    }

    /// A failing sensor outranks an omission: red is the stronger verdict.
    #[test]
    fn failure_outranks_an_omitted_core_sensor() {
        let dir = tempfile::tempdir().unwrap();
        let baseline = run(
            &config(vec![spec("bad", &["false"])]),
            dir.path(),
            &["test".to_owned()],
        )
        .unwrap();
        assert_eq!(baseline.state, BaselineState::Red);
    }

    /// Failing sensors report red with a bounded diagnostic tail.
    #[test]
    fn failing_sensors_are_red_with_detail() {
        let dir = tempfile::tempdir().unwrap();
        let baseline = run(
            &config(vec![spec("bad", &["sh", "-c", "echo boom; exit 1"])]),
            dir.path(),
            &[],
        )
        .unwrap();
        assert_eq!(baseline.state, BaselineState::Red);
        assert_eq!(baseline.failed, vec!["bad".to_owned()]);
        assert!(baseline.failures[0].detail.contains("boom"));
    }

    /// `allow_failure` failures do not make the baseline red.
    #[test]
    fn allow_failure_softens_baseline() {
        let dir = tempfile::tempdir().unwrap();
        let mut sensor = spec("advisory", &["false"]);
        sensor.allow_failure = true;
        let baseline = run(&config(vec![sensor]), dir.path(), &[]).unwrap();
        assert_eq!(baseline.state, BaselineState::Green);
    }
}
