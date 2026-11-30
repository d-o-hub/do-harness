//! Optional executable scenario bindings over existing verification evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::evidence::EvidenceDocument;

mod report;
use report::{Report, outcome, parse_report};

pub(crate) const MAPPING_PATH: &str = "plans/verification-scenarios.json";
const VERSION: u32 = 1;
const MAX_SCENARIOS: usize = 256;
/// Upper bound on the mapping file: a hand-written contract, not a data feed.
const MAX_MAPPING_BYTES: u64 = 256 * 1024;
/// Upper bound on rows a runner may report. A larger report is not evidence.
const MAX_REPORT_ROWS: usize = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mapping {
    schema_version: u32,
    signal_set: String,
    #[serde(default)]
    enforce: bool,
    requirements: Vec<Requirement>,
    #[serde(skip)]
    input_digest: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirement {
    id: String,
    source: String,
    /// Branches the requirement must demonstrate. A declared branch with no
    /// scenario is invalid configuration, not a silently missing row.
    #[serde(default)]
    required_branches: Vec<Branch>,
    scenarios: Vec<Scenario>,
}

/// One declared scenario. A scenario may be *declared but unmapped*: present in
/// the inventory with no sensor and no test id yet. It is reported as
/// [`ScenarioOutcome::Unmapped`] and can never read as passed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    id: String,
    expected: Branch,
    /// Declared together with `test_id`, or both omitted.
    #[serde(default)]
    sensor: Option<String>,
    /// The runner's exact test identity, declared with `sensor`.
    #[serde(default)]
    test_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(super) enum Branch {
    Accept,
    Reject,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TestResults {
    scenario_schema_version: u32,
    tests: Vec<TestResult>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TestResult {
    id: String,
    branch: Branch,
    outcome: TestOutcome,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum TestOutcome {
    Passed,
    Failed,
    Skipped,
}

/// One mapped requirement/scenario binding exposed to scope selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Binding {
    /// Declared requirement identifier.
    pub requirement: String,
    /// Repository-relative spec source the requirement is declared in.
    pub source: String,
    /// Declared scenario identifier.
    pub scenario: String,
    /// Registered sensor that executes the scenario.
    pub sensor: String,
}

/// Disposition of one declared scenario in a recorded run.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioOutcome {
    /// Declared without a sensor/test binding: the inventory names the branch
    /// but nothing executes it. Never a pass, in advisory or enforced mode.
    Unmapped,
    /// The identified test executed and observed the expected branch.
    Passed,
    /// The test failed or observed a different branch.
    Failed,
    /// The runner declared the identified test skipped.
    Skipped,
    /// The sensor did not execute or the result omitted the identified test.
    NotRun,
    /// The runner did not report an unambiguous versioned result.
    Unknown,
}

/// Stable, bounded diagnostics retained with the verification artifact.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScenarioResult {
    /// Declared requirement identifier.
    pub requirement: String,
    /// Declared scenario identifier.
    pub scenario: String,
    /// Registered sensor responsible for executing the scenario, absent for a
    /// scenario declared without a binding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor: Option<String>,
    /// Exact test identifier reported by the runner, absent for a scenario
    /// declared without a binding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_id: Option<String>,
    /// Observed execution outcome.
    pub outcome: ScenarioOutcome,
}

/// Loads the optional contract and includes its source files in the existing
/// evidence provenance, for the one signal set explicitly covered by it.
pub(crate) fn configure(
    root: &Path,
    cfg: &mut Config,
    set: Option<&str>,
) -> Result<Option<Mapping>> {
    let Some(set) = set else { return Ok(None) };
    let path = root.join(MAPPING_PATH);
    match std::fs::symlink_metadata(&path) {
        Ok(metadata) => {
            ensure!(metadata.is_file(), "{MAPPING_PATH} must be a regular file");
            ensure!(
                metadata.len() <= MAX_MAPPING_BYTES,
                "{MAPPING_PATH} is larger than {MAX_MAPPING_BYTES} bytes"
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context(MAPPING_PATH),
    }
    validate_path(&root.canonicalize()?, MAPPING_PATH)?;
    let bytes = std::fs::read(&path).context(MAPPING_PATH)?;
    let mut mapping: Mapping = serde_json::from_slice(&bytes).context(MAPPING_PATH)?;
    if mapping.signal_set != set {
        return Ok(None);
    }
    let inputs = mapping.validate(root, cfg)?;
    if cfg.sensors.is_empty() {
        cfg.sensors = cfg.effective_sensors().to_vec();
    }
    for sensor in &mut cfg.sensors {
        if let Some(paths) = inputs.get(&sensor.name) {
            for path in paths.iter().copied().chain([MAPPING_PATH]) {
                insert_path(&mut sensor.coverage_inputs, path);
                if !sensor.when_changed.is_empty() {
                    insert_path(&mut sensor.when_changed, path);
                }
            }
        }
    }
    mapping.input_digest = crate::fingerprint::config_digest(Some(&bytes));
    Ok(Some(mapping))
}

fn insert_path(paths: &mut Vec<String>, path: &str) {
    if !paths.iter().any(|existing| existing == path) {
        paths.push(path.to_owned());
    }
}

impl Mapping {
    fn validate(&self, root: &Path, cfg: &Config) -> Result<BTreeMap<String, BTreeSet<&str>>> {
        ensure!(
            self.schema_version == VERSION,
            "unsupported scenario mapping schema"
        );
        let set = cfg
            .signal_sets
            .get(&self.signal_set)
            .context("unknown scenario signal set")?;
        let count: usize = self.requirements.iter().map(|r| r.scenarios.len()).sum();
        ensure!(
            (1..=MAX_SCENARIOS).contains(&count),
            "mapping needs 1 to {MAX_SCENARIOS} scenarios"
        );
        let root = root.canonicalize()?;
        let mut requirement_ids = BTreeSet::new();
        let mut scenario_ids = BTreeSet::new();
        let mut bindings = BTreeSet::new();
        let mut inputs: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        for requirement in &self.requirements {
            ensure!(
                valid_id(&requirement.id) && requirement_ids.insert(&requirement.id),
                "invalid or duplicate requirement id '{}'",
                requirement.id
            );
            ensure!(
                !requirement.scenarios.is_empty(),
                "requirement '{}' has no scenarios",
                requirement.id
            );
            validate_path(&root, &requirement.source)?;
            let declared: BTreeSet<&Branch> = requirement
                .scenarios
                .iter()
                .map(|scenario| &scenario.expected)
                .collect();
            let mut required = BTreeSet::new();
            for branch in &requirement.required_branches {
                ensure!(
                    required.insert(branch),
                    "requirement '{}' declares branch {branch:?} twice",
                    requirement.id
                );
                ensure!(
                    declared.contains(branch),
                    "requirement '{}' requires branch {branch:?} but no scenario declares it",
                    requirement.id
                );
            }
            let mut branches = BTreeSet::new();
            for scenario in &requirement.scenarios {
                ensure!(
                    valid_id(&scenario.id) && scenario_ids.insert(&scenario.id),
                    "invalid or duplicate scenario id '{}'",
                    scenario.id
                );
                // One scenario per branch: two scenarios claiming the same
                // branch of one requirement cannot both be the evidence for it.
                ensure!(
                    branches.insert(&scenario.expected),
                    "requirement '{}' declares branch {:?} twice",
                    requirement.id,
                    scenario.expected
                );
                match (&scenario.sensor, &scenario.test_id) {
                    (None, None) => {
                        // Declared but unmapped: nothing to bind and nothing to
                        // prove. Reported as `unmapped`, never passed.
                        continue;
                    }
                    (Some(sensor), Some(test_id)) => {
                        ensure!(
                            set.contains(sensor),
                            "scenario '{}' references a sensor outside its signal set",
                            scenario.id
                        );
                        ensure!(
                            valid_id(test_id) && bindings.insert((sensor, test_id)),
                            "invalid or ambiguous test identity for scenario '{}'",
                            scenario.id
                        );
                        inputs
                            .entry(sensor.clone())
                            .or_default()
                            .insert(&requirement.source);
                    }
                    _ => anyhow::bail!(
                        "scenario '{}' must declare both `sensor` and `test_id`, or neither",
                        scenario.id
                    ),
                }
            }
        }
        Ok(inputs)
    }

    /// One requirement/scenario binding, for affected-scope selection.
    ///
    /// Only mapped scenarios (`sensor` + `test_id`) are bindings: an unmapped
    /// declaration names no executor, so it cannot select one.
    pub(crate) fn bindings(&self) -> Vec<Binding> {
        self.requirements
            .iter()
            .flat_map(|requirement| {
                requirement.scenarios.iter().filter_map(move |scenario| {
                    let sensor = scenario.sensor.clone()?;
                    Some(Binding {
                        requirement: requirement.id.clone(),
                        source: requirement.source.clone(),
                        scenario: scenario.id.clone(),
                        sensor,
                    })
                })
            })
            .collect()
    }

    /// Every declared `(requirement, scenario)` identity in the mapping.
    pub(crate) fn identities(&self) -> BTreeSet<(&str, &str)> {
        self.requirements
            .iter()
            .flat_map(|requirement| {
                requirement
                    .scenarios
                    .iter()
                    .map(move |scenario| (requirement.id.as_str(), scenario.id.as_str()))
            })
            .collect()
    }

    pub(crate) fn enforces(&self) -> bool {
        self.enforce
    }

    /// Computes the disposition of every declared scenario for one run.
    ///
    /// This runs *before* anything is printed or persisted, so the verify
    /// report, the evidence artifact, and `status` all describe the same rows.
    /// It reads only the report's own sensor results and coverage markers.
    pub(crate) fn evaluate(
        &self,
        root: &Path,
        report: &crate::report::VerifyReport,
    ) -> ScenarioDisposition {
        let current = std::fs::read(root.join(MAPPING_PATH)).ok();
        let invalidation = (crate::fingerprint::config_digest(current.as_deref())
            != self.input_digest)
            .then(|| "scenario_mapping_changed_during_run".to_owned());
        // Coverage markers come from the sensors' own captured output, the same
        // bytes the evidence artifact seals: the printed report and the stored
        // rows therefore cannot disagree.
        let parsed: BTreeMap<&str, Report> = report
            .sensors
            .iter()
            .map(|sensor| {
                let report = match crate::evidence::coverage_from_output(&sensor.output) {
                    Some(coverage) => parse_report(&coverage),
                    None => Report::Absent,
                };
                (sensor.name.as_str(), report)
            })
            .collect();
        let mut results = Vec::new();
        for requirement in &self.requirements {
            for scenario in &requirement.scenarios {
                let outcome = match (&scenario.sensor, &scenario.test_id) {
                    (Some(sensor), Some(test_id)) => {
                        match report.sensors.iter().find(|entry| &entry.name == sensor) {
                            // A reused or not-run sensor executed nothing, so it
                            // cannot prove an execution even when its verdict is
                            // a pass.
                            Some(entry)
                                if entry.execution == crate::report::Execution::Ran
                                    && entry.exit_code.is_some() =>
                            {
                                outcome(
                                    test_id,
                                    scenario.expected,
                                    parsed.get(sensor.as_str()),
                                    entry.ok && !entry.warned,
                                )
                            }
                            _ => ScenarioOutcome::NotRun,
                        }
                    }
                    _ => ScenarioOutcome::Unmapped,
                };
                results.push(ScenarioResult {
                    requirement: requirement.id.clone(),
                    scenario: scenario.id.clone(),
                    sensor: scenario.sensor.clone(),
                    test_id: scenario.test_id.clone(),
                    outcome,
                });
            }
        }
        ScenarioDisposition {
            results,
            invalidation,
            enforced: self.enforce,
        }
    }
}

/// The computed scenario rows for one run, before they are printed or stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScenarioDisposition {
    /// One row per declared scenario, in mapping order.
    pub results: Vec<ScenarioResult>,
    /// Set when the mapping changed while the run executed.
    pub invalidation: Option<String>,
    /// Whether the mapping enforces its rows for this signal set.
    pub enforced: bool,
}

impl ScenarioDisposition {
    /// Whether an enforced row keeps the run from passing.
    ///
    /// Advisory mappings report the same rows and change no verdict.
    pub(crate) fn blocks(&self) -> bool {
        self.enforced
            && self
                .results
                .iter()
                .any(|result| result.outcome != ScenarioOutcome::Passed)
    }

    /// Scenario identifiers that did not pass, in mapping order.
    pub(crate) fn blocking(&self) -> Vec<&str> {
        self.results
            .iter()
            .filter(|result| result.outcome != ScenarioOutcome::Passed)
            .map(|result| result.scenario.as_str())
            .collect()
    }

    /// Stores the rows in the evidence artifact.
    pub(crate) fn apply(&self, document: &mut EvidenceDocument) {
        if let Some(reason) = &self.invalidation {
            document.invalidated_reason = Some(reason.clone());
        }
        if self.enforced && self.blocks() {
            "fail".clone_into(&mut document.summary.verdict);
        }
        document.scenario_results = self.results.clone();
    }
}

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn validate_path(root: &Path, value: &str) -> Result<()> {
    let path = Path::new(value);
    ensure!(
        !value.is_empty()
            && !value.contains(['*', '?', '[', ']', '{', '}', '\\'])
            && path.components().all(|c| matches!(c, Component::Normal(_))),
        "scenario source path must be a literal repository-relative file: {value}"
    );
    let resolved = root
        .join(path)
        .canonicalize()
        .with_context(|| format!("missing scenario source {value}"))?;
    ensure!(
        resolved.starts_with(root) && resolved.is_file(),
        "invalid scenario source {value}"
    );
    Ok(())
}
