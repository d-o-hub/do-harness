#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use crate::config::{Config, HooksConfig, SensorSpec};

mod advisory;
mod blocked;
mod dry_run;
mod filters;
mod retry;
mod severity;
mod vacuous_gate;

fn config_with(specs: &[(&str, &[&str])]) -> Config {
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
        sensors: specs
            .iter()
            .map(|(name, argv)| SensorSpec {
                kind: None,
                fix: None,
                name: (*name).to_owned(),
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
            })
            .collect(),
        jobs: None,
        repairs: Vec::new(),
    }
}
