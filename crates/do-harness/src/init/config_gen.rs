//! Rust pack config generation for `do-harness init`.
//!
//! Split from `init.rs` to keep the module under the repository line ceiling.

use std::collections::BTreeMap;

use anyhow::{Context, Result};

use super::detect;

/// Core sensors AGENTS.md section 6 names as the feedback loop. A pack that
/// omits one of them cannot report a clean green baseline: the omitted sensor
/// never ran, so the pass is not full evidence (section 4, "No Vacuous Gates").
pub(crate) const CORE_SENSORS: &[&str] = &["fmt", "check", "clippy", "test"];

/// Core sensors the generated pack left out, in pack order.
pub(crate) fn omitted_core_sensors(candidates: &[detect::Candidate]) -> Vec<String> {
    CORE_SENSORS
        .iter()
        .filter(|name| {
            candidates
                .iter()
                .any(|candidate| candidate.name == **name && !candidate.included)
        })
        .map(|name| (*name).to_owned())
        .collect()
}

/// Version pins the release preflight compares; also the generated sensor's
/// applicability scope, so editing a pin re-runs it in a `--changed` run.
pub(crate) const RELEASE_PIN_GLOBS: &[&str] =
    &["VERSION", "Cargo.toml", "**/Cargo.toml", "**/package.json"];

/// The `release-preflight` sensor for the generated config.
///
/// It is generated here rather than shipped in `config::rust_pack()` because
/// `init` writes the script it calls: the sensor only exists where that file
/// does. It runs the preflight's offline half (version pins agree) so
/// `feedback`/`verification` need no network; the release-time comparison
/// against published releases stays in `plans/RELEASING.md`, because the
/// committed version legitimately equals the last release between releases
/// and a sensor failing on that would gate every ordinary run.
fn release_preflight_spec() -> crate::config::SensorSpec {
    crate::config::SensorSpec {
        kind: None,
        fix: None,
        name: "release-preflight".to_owned(),
        argv: vec![
            "bash".to_owned(),
            "scripts/check-release-preflight.sh".to_owned(),
        ],
        retry: None,
        timeout_justification: None,
        max_output_bytes: None,
        environment_allowlist: None,
        redact_env: Vec::new(),
        timeout: None,
        severity: None,
        allow_failure: false,
        transient_exit_codes: Vec::new(),
        when_changed: RELEASE_PIN_GLOBS
            .iter()
            .map(|glob| (*glob).to_owned())
            .collect(),
        artifacts: Vec::new(),
        environment_inputs: Vec::new(),
        coverage_inputs: Vec::new(),
        inputs: Vec::new(),
    }
}

/// Renders the Rust `do-harness.toml` for the included sensors.
///
/// Signal sets are derived from the pack: feedback is the fast subset,
/// verification covers every ordinary sensor except `coverage`, `main` is the
/// strict post-merge ordinary gate, and release covers every included sensor
/// (`release-preflight` included — it is offline).
/// Hooks are filtered to included sensors too, so a missing tool cannot make a
/// hook fail.
pub(crate) fn generate_rust_config(sensors: &[crate::config::SensorSpec]) -> Result<String> {
    let mut sensors = sensors.to_vec();
    // Only where the pack proved a shell: the other script-backed sensors are
    // omitted without one, and the preflight script is shell too.
    if sensors
        .iter()
        .any(|spec| spec.argv.first().is_some_and(|arg| arg == "bash"))
    {
        sensors.push(release_preflight_spec());
    }
    let names: Vec<&str> = sensors.iter().map(|spec| spec.name.as_str()).collect();
    let mut signal_sets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // `loc` is in the fast loop because the generated pre-commit hook runs it:
    // a set that omitted it would be a different check than the commit it
    // stands for.
    let feedback = ["fmt", "check", "clippy", "loc"]
        .iter()
        .filter(|name| names.contains(name))
        .map(ToString::to_string)
        .collect();
    let verification: Vec<String> = names
        .iter()
        .filter(|name| **name != "coverage")
        .map(ToString::to_string)
        .collect();
    let full = names.iter().map(ToString::to_string).collect::<Vec<_>>();
    signal_sets.insert("feedback".to_owned(), feedback);
    signal_sets.insert("main".to_owned(), verification.clone());
    signal_sets.insert("verification".to_owned(), verification);
    signal_sets.insert("release".to_owned(), full);
    let pre_commit = ["fmt", "loc"]
        .iter()
        .filter(|name| names.contains(name))
        .map(ToString::to_string)
        .collect();
    let cfg = crate::config::Config {
        schema_version: crate::config::CONFIG_SCHEMA_VERSION,
        contract_version: Some(crate::config::INITIAL_CONTRACT_VERSION.to_owned()),
        language: Some("rust".to_owned()),
        hooks: crate::config::HooksConfig {
            pre_commit,
            pre_push: Vec::new(),
            protected_branches: crate::config::default_protected_branches(),
        },
        signal_sets,
        env: std::collections::BTreeMap::new(),
        sensors,
        jobs: None,
        repairs: Vec::new(),
        pr: crate::pr::author_policy::PrConfig::default(),
        generated_paths: Vec::new(),
        release: crate::config::ReleaseConfig::default(),
        loc: crate::config::LocConfig::default(),
        guides: crate::config::GuidesConfig::default(),
        eval_plan: crate::config::EvalPlanConfig::default(),
    };
    let body = toml::to_string(&cfg).context("failed to render generated config")?;
    Ok(format!(
        "# do-harness.toml — generated by `do-harness init` from detected tooling.\n\
         # Edit freely; `do-harness explain --set verification --changed` shows what applies.\n{body}"
    ))
}
