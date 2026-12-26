//! Advisory (`allow_failure`, `SKIP:` marker) behavior tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use super::super::{VerifyOpts, verify};
use super::config_with;
use crate::config::{Config, HooksConfig, SensorSpec};

/// An `allow_failure` sensor never flips the gate to fail, but failure is recorded.
#[test]
fn allow_failure_sensor_does_not_fail_gate_but_surfaces_output() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = Config {
        schema_version: crate::config::CONFIG_SCHEMA_VERSION,
        contract_version: None,
        pr: crate::pr::author_policy::PrConfig::default(),
        generated_paths: Vec::new(),
        release: crate::config::ReleaseConfig::default(),
        loc: crate::config::LocConfig::default(),
        guides: crate::config::GuidesConfig::default(),
        eval_plan: crate::config::EvalPlanConfig::default(),
        language: None,
        hooks: HooksConfig::default(),
        signal_sets: BTreeMap::new(),
        env: BTreeMap::new(),
        sensors: vec![SensorSpec {
            kind: None,
            fix: None,
            name: "advisory".to_owned(),
            argv: vec![
                "sh".to_owned(),
                "-c".to_owned(),
                "echo 'something wrong'; exit 1".to_owned(),
            ],
            retry: None,
            timeout_justification: None,
            max_output_bytes: None,
            environment_allowlist: None,
            redact_env: Vec::new(),
            timeout: None,
            severity: None,
            allow_failure: true,
            transient_exit_codes: vec![],
            artifacts: Vec::new(),
            environment_inputs: Vec::new(),
            coverage_inputs: Vec::new(),
            inputs: Vec::new(),
            when_changed: vec![],
        }],
        jobs: None,
        repairs: Vec::new(),
    };

    let report = verify(
        &cfg,
        dir.path(),
        &VerifyOpts {
            fail_fast: false,
            only: vec![],
            exclude: vec![],
            blocked: vec![],
            ..Default::default()
        },
    )
    .expect("verify");

    assert!(report.ok);
    assert_eq!(report.failed.len(), 0);
    assert!(!report.sensors[0].ok);
    assert!(report.sensors[0].allow_failure);
    assert!(report.sensors[0].output.contains("something wrong"));
}

/// A passing sensor whose output carries a `SKIP:` marker is warned, not
/// failed: the local gate stays green while evidence records the skip.
#[test]
fn skip_marker_warns_without_failing_gate() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = config_with(&[(
        "skippy",
        &["bash", "-c", "echo 'SKIP: tool missing'; exit 0"],
    )]);
    let report = verify(
        &cfg,
        dir.path(),
        &VerifyOpts {
            fail_fast: false,
            only: vec![],
            exclude: vec![],
            blocked: vec![],
            ..Default::default()
        },
    )
    .expect("verify");

    assert!(report.ok);
    assert_eq!(report.failed.len(), 0);
    assert!(report.sensors[0].ok);
    assert!(report.sensors[0].warned);
}
