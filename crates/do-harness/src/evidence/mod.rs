//! Evidence artifact writer for `do-harness verify --evidence`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::artifacts::EvidenceArtifact;
use crate::config::Config;
use crate::report::VerifyReport;

mod write;
pub(crate) use write::write as write_document;

pub(crate) mod running;

pub const EVIDENCE_SCHEMA_VERSION: u32 = 6;

/// Oldest readable fingerprinted schema. v3/v4 parse with defaults, but need
/// regeneration because they lack the v5 canonical input manifest.
pub const MIN_CURRENT_SCHEMA_VERSION: u32 = 3;

/// A sensor skipped by change-aware selection, with its reason.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceSkipped {
    /// Sensor name as configured.
    pub name: String,
    /// Why the sensor was not applicable (mirrors the explain reason).
    pub reason: String,
}

/// Change-aware selection input recorded with the evidence.
///
/// Records the revisions that produced the selection so a later `status`
/// never reuses a passing range result after the head or base moved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceSelection {
    /// `all` | `working-tree` | `range` | `working-tree+range`.
    pub mode: String,
    /// `--since` ref as requested, when range selection was used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Commit the requested ref resolved to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_sha: Option<String>,
    /// `HEAD` commit the range was compared against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_sha: Option<String>,
    /// Merge base the range diff started from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_base_sha: Option<String>,
    /// Changed repository-relative paths driving selection, sorted.
    pub changed_files: Vec<String>,
    /// Why discovery failed closed, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_error: Option<String>,
    /// Sensors selected by applicability, with reasons; empty when the
    /// artifact predates reason recording.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected: Vec<crate::applicability::Selected>,
}

impl EvidenceSelection {
    /// Builds the recorded selection from a resolved change selection.
    #[must_use]
    pub fn from_changes(
        changes: &crate::changes::ChangeSelection,
        selected: &[crate::applicability::Selected],
    ) -> Self {
        let range = changes.range.as_ref();
        Self {
            mode: changes.mode.as_str().to_owned(),
            since: range.map(|r| r.requested.clone()),
            base_sha: range.map(|r| r.base_sha.clone()),
            head_sha: range.map(|r| r.head_sha.clone()),
            merge_base_sha: range.map(|r| r.merge_base_sha.clone()),
            changed_files: changes.paths().iter().map(ToString::to_string).collect(),
            discovery_error: changes.changed.discovery_error.clone(),
            selected: selected.to_vec(),
        }
    }
}

/// Single sensor result in the evidence artifact.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceSensor {
    /// Process failure and bounded-output observations; absent in older artifacts.
    #[serde(
        default,
        skip_serializing_if = "crate::report::ExecutionDetails::is_empty"
    )]
    pub details: crate::report::ExecutionDetails,
    /// Sensor name as configured.
    pub name: String,
    /// Exact argv executed (including the program).
    pub argv: Vec<String>,
    /// `"pass"` | `"fail"` | `"warn"` | `"skip"`.
    pub verdict: String,
    /// Process exit code, when the sensor ran.
    pub exit_code: Option<i32>,
    /// Wall-clock duration in milliseconds, when the sensor ran.
    pub duration_ms: Option<u64>,
    /// SHA-256 (hex) of the captured sensor output; empty when not run.
    pub output_sha256: String,
    /// SHA-256 digests of artifacts the sensor declared and produced.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<EvidenceArtifact>,
    /// Whether a beat was persisted for this sensor.
    pub recorded: bool,
}

/// Aggregated summary of sensor verdicts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceSummary {
    pub pass: usize,
    pub fail: usize,
    pub skip: usize,
    pub verdict: String, // "pass" | "fail"
}

/// Schema-versioned evidence document.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceDocument {
    pub schema_version: u32,
    /// Canonical input provenance. Historical evidence parses without it but is stale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_manifest: Option<crate::provenance::InputManifest>,
    pub tool: String,
    pub harness_version: String,
    pub git_sha: Option<String>,
    pub started_at: i64,
    pub finished_at: i64,
    pub root: String,
    pub task_id: Option<i64>,
    pub sensor_pack: String,
    /// Development signal set selected via `--set`; absent for full runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal_set: Option<String>,
    /// Workspace fingerprint (`sha256:…`) of the post-run working tree.
    pub workspace_fingerprint: String,
    /// Effective run-policy fingerprint (`sha256:…`).
    pub policy_fingerprint: String,
    /// Policy fingerprint without the signal-set name (`sha256:…`).
    pub config_fingerprint: String,
    /// Whether the run used `--changed` selection.
    pub changed: bool,
    /// Change-aware selection input and resolved revisions; absent for
    /// unfiltered runs and older artifacts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<EvidenceSelection>,
    /// Explicit reason if evidence was invalidated during run, naming the
    /// sensors whose inputs moved (e.g. `inputs_changed_during_run: test`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalidated_reason: Option<String>,
    pub sensors: Vec<EvidenceSensor>,
    /// Sensors skipped by change-aware selection, with reasons.
    pub skipped: Vec<EvidenceSkipped>,
    /// Machine-readable coverage manifests reported by sensors via
    /// `COVERAGE: <json>` markers, keyed by sensor name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub coverage: BTreeMap<String, serde_json::Value>,
    /// Outcomes from an opted-in scenario mapping, sealed with the run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario_results: Vec<ScenarioResult>,
    pub summary: EvidenceSummary,
    /// Previous artifact's chain hash, when one existed in the same workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_hash: Option<String>,
    /// SHA-256 hash chaining this artifact to the previous one.
    #[serde(default)]
    pub chain_hash: String,
}

impl EvidenceDocument {
    /// `--strict` rejects anything weak: skips, missing exit codes or
    /// durations, or an unsealed document without a chain hash.
    #[must_use]
    pub fn is_strict_clean(&self) -> bool {
        self.invalidated_reason.is_none()
            && self.summary.verdict == "pass"
            && self.summary.skip == 0
            && !self.chain_hash.is_empty()
            && self
                .sensors
                .iter()
                .all(|s| s.verdict != "skip" && s.exit_code.is_some() && s.duration_ms.is_some())
    }

    /// Seals the document into the hash chain, linking it to `prev`.
    ///
    /// The payload excludes `prev_hash`/`chain_hash`, so `verify_chain` can
    /// recompute it from the artifact alone.
    ///
    /// # Errors
    ///
    /// Returns an error when the canonical payload cannot be serialized.
    pub fn seal(&mut self, prev: Option<String>) -> Result<(), serde_json::Error> {
        let mut payload = serde_json::json!({
            "schema_version": self.schema_version,
            "tool": self.tool,
            "harness_version": self.harness_version,
            "git_sha": self.git_sha,
            "started_at": self.started_at,
            "finished_at": self.finished_at,
            "root": self.root,
            "task_id": self.task_id,
            "sensor_pack": self.sensor_pack,
            "signal_set": self.signal_set,
            "workspace_fingerprint": self.workspace_fingerprint,
            "policy_fingerprint": self.policy_fingerprint,
            "config_fingerprint": self.config_fingerprint,
            "changed": self.changed,
            "invalidated_reason": self.invalidated_reason,
            "sensors": self.sensors,
            "skipped": self.skipped,
            "coverage": self.coverage,
            "summary": self.summary,
        });
        // Conditional like `input_manifest`: older artifacts have no selection
        // block, and adding a null key would break their chain verification.
        if let Some(selection) = &self.selection {
            payload["selection"] = serde_json::to_value(selection)?;
        }
        if let Some(manifest) = &self.input_manifest {
            payload["input_manifest"] = serde_json::to_value(manifest)?;
        }
        if !self.scenario_results.is_empty() {
            payload["scenario_results"] = serde_json::to_value(&self.scenario_results)?;
        }
        let canonical = do_harness_types::canonical_value(&payload)?;
        self.chain_hash = do_harness_types::chain_hash(prev.as_deref(), &canonical);
        self.prev_hash = prev;
        Ok(())
    }

    /// Recomputes the chain hash and compares it to the stored value.
    #[must_use]
    pub fn verify_chain(&self, prev: Option<&str>) -> bool {
        let mut probe = self.clone();
        let stored = self.chain_hash.clone();
        if probe.seal(prev.map(ToString::to_string)).is_err() {
            return false;
        }
        probe.chain_hash == stored
    }

    /// Creates an evidence document from a completed verify run.
    #[allow(clippy::too_many_lines)]
    pub fn from_run(report: &VerifyReport, meta: &RunMeta<'_>) -> Self {
        let git_sha = resolve_git_sha(meta.root);
        let sensor_pack = meta
            .cfg
            .language
            .clone()
            .unwrap_or_else(|| "rust".to_string());

        let active_specs = meta.cfg.effective_sensors();
        let selected_specs: Vec<_> = active_specs
            .iter()
            .filter(|spec| meta.selected.contains(&spec.name))
            .collect();

        let mut sensors = Vec::new();
        let mut coverage = BTreeMap::new();
        let mut pass_count = 0;
        let mut fail_count = 0;
        let mut skip_count = 0;

        for spec in &selected_specs {
            if let Some(res) = report.sensors.iter().find(|r| r.name == spec.name) {
                // A reused pass is not a fresh observation: it is recorded
                // as a skip with no exit code, duration, output, or
                // artifacts, and it makes the summary non-pass.
                if res.execution == crate::report::Execution::Reused {
                    skip_count += 1;
                    sensors.push(reused_sensor(spec));
                    continue;
                }
                let artifacts = crate::artifacts::resolve(meta.root, &spec.artifacts);
                let mut verdict = if res.ok && res.warned {
                    "warn"
                } else if res.ok {
                    "pass"
                } else if res.allow_failure {
                    // Advisory failures (warn severity, below-baseline
                    // findings, quarantines) are recorded as `warn`: the
                    // local gate stays green, but the evidence summary is
                    // still non-pass so `--strict` and `status` stay honest.
                    "warn"
                } else {
                    "fail"
                };
                // A declared artifact glob that matched nothing is weak
                // evidence: demote a pass to warn so strict/status stay
                // honest. Never overwrite a hard failure or an advisory
                // warning — missing artifacts must not mask them.
                if verdict == "pass"
                    && !spec.artifacts.is_empty()
                    && (artifacts.is_empty() || artifacts.iter().any(|a| a.sha256 == "unreadable"))
                {
                    verdict = "warn";
                }
                match verdict {
                    "pass" => pass_count += 1,
                    _ => fail_count += 1,
                }
                if let Some(value) = coverage_from_output(&res.output) {
                    coverage.insert(spec.name.clone(), value);
                }

                sensors.push(EvidenceSensor {
                    name: spec.name.clone(),
                    argv: redacted_argv(spec),
                    verdict: verdict.to_string(),
                    exit_code: res.exit_code,
                    duration_ms: Some(res.duration_ms),
                    output_sha256: output_sha256(&res.output),
                    artifacts,
                    // A beat exists only for results this run executed and
                    // persisted; a blocked, quarantined, or cancelled sensor
                    // never wrote one.
                    details: res.details.clone(),
                    recorded: meta.record && res.execution == crate::report::Execution::Ran,
                });
            } else {
                skip_count += 1;
                sensors.push(EvidenceSensor {
                    name: spec.name.clone(),
                    argv: redacted_argv(spec),
                    verdict: "skip".to_string(),
                    exit_code: None,
                    duration_ms: None,
                    output_sha256: String::new(),
                    artifacts: Vec::new(),
                    details: crate::report::ExecutionDetails::default(),
                    recorded: false,
                });
            }
        }

        // Any skip (reused pass, cancelled, or unreported selection) or invalidation
        // makes the evidence non-pass: `status` must never report green on a run
        // that did not freshly observe every selected sensor without mid-run mutation.
        let summary_verdict =
            if meta.invalidated_reason.is_none() && fail_count == 0 && skip_count == 0 {
                "pass"
            } else {
                "fail"
            };

        EvidenceDocument {
            schema_version: EVIDENCE_SCHEMA_VERSION,
            input_manifest: Some(crate::provenance::InputManifest::capture(
                meta.root,
                &selected_specs,
                meta.config_bytes,
                meta.changes,
            )),
            tool: "do-harness".to_owned(),
            harness_version: env!("CARGO_PKG_VERSION").to_owned(),
            git_sha,
            started_at: meta.started_at,
            finished_at: meta.finished_at,
            root: meta.root.display().to_string(),
            task_id: meta.task,
            sensor_pack,
            signal_set: meta.set.map(ToOwned::to_owned),
            workspace_fingerprint: meta.fingerprints.workspace.clone(),
            policy_fingerprint: meta.fingerprints.policy.clone(),
            config_fingerprint: meta.fingerprints.config.clone(),
            changed: meta.changed,
            selection: meta.selection.clone(),
            invalidated_reason: meta.invalidated_reason.clone(),
            sensors,
            skipped: meta.skipped.clone(),
            coverage,
            scenario_results: Vec::new(),
            summary: EvidenceSummary {
                pass: pass_count,
                fail: fail_count,
                skip: skip_count,
                verdict: summary_verdict.to_string(),
            },
            prev_hash: None,
            chain_hash: String::new(),
        }
    }
}

pub use crate::scenarios::ScenarioResult;

/// Run metadata for [`EvidenceDocument::from_run`] beyond the report itself.
#[derive(Debug, Clone)]
pub struct RunMeta<'a> {
    /// Configuration the run executed under.
    pub cfg: &'a Config,
    /// Raw bytes of the loaded policy, including an explicit alternate policy.
    pub config_bytes: Option<&'a [u8]>,
    /// Workspace root the run executed from.
    pub root: &'a Path,
    /// Selected signal-set name; `None` for full runs.
    pub set: Option<&'a str>,
    /// Ordered sensor names the run targeted (after `--set`/`--only`/
    /// `--exclude` filtering); sensors without a report entry are recorded
    /// as `skip`.
    pub selected: &'a [String],
    /// Post-execution workspace/policy fingerprints.
    pub fingerprints: crate::fingerprint::Fingerprints,
    /// Whether the run used `--changed` selection.
    pub changed: bool,
    /// Change-aware selection input and resolved revisions, when filtered.
    pub selection: Option<EvidenceSelection>,
    /// The resolved change selection behind the input manifest, when filtered.
    pub changes: Option<&'a crate::changes::ChangeSelection>,
    /// Sensors skipped by change-aware selection, with reasons.
    pub skipped: Vec<EvidenceSkipped>,
    /// Task id scoping persisted beats, when recording.
    pub task: Option<i64>,
    /// Whether `--record` persisted executed results as beats; evidence
    /// marks a sensor `recorded` only when a beat was actually written.
    pub record: bool,
    /// Unix timestamp when the run started.
    pub started_at: i64,
    /// Unix timestamp when the run finished.
    pub finished_at: i64,
    /// Explicit reason if evidence was invalidated during run.
    pub invalidated_reason: Option<String>,
}

/// Evidence record for a sensor whose verdict was reused from a recorded
/// passing beat: a skip that carries no fresh observation.
fn reused_sensor(spec: &crate::config::SensorSpec) -> EvidenceSensor {
    EvidenceSensor {
        name: spec.name.clone(),
        argv: redacted_argv(spec),
        verdict: "skip".to_string(),
        exit_code: None,
        duration_ms: None,
        output_sha256: String::new(),
        artifacts: Vec::new(),
        details: crate::report::ExecutionDetails::default(),
        recorded: false,
    }
}

/// Lowercase hex SHA-256 of a sensor's captured output.
fn output_sha256(output: &str) -> String {
    use sha2::{Digest, Sha256};

    hex::encode(Sha256::digest(output.as_bytes()))
}

/// Parses the final `COVERAGE: <json>` marker in captured output.
///
/// The *last* marker is authoritative, and only the last: a sensor that prints a
/// valid report and then a malformed one must not fall back to the earlier
/// bytes. A trailing marker that does not parse therefore records no coverage at
/// all, which consumers treat as `unknown` for a mapped scenario — never as a
/// pass, and never as the previous report.
pub(crate) fn coverage_from_output(output: &str) -> Option<serde_json::Value> {
    let rest = output
        .lines()
        .rev()
        .find_map(|line| line.trim_start().strip_prefix("COVERAGE:").map(str::trim))?;
    serde_json::from_str(rest).ok()
}

/// Resolves git commit SHA at runtime or falls back to compile-time env var.
fn resolve_git_sha(root: &Path) -> Option<String> {
    if let Ok(output) = crate::changes::git_command(root)
        .args(["rev-parse", "HEAD"])
        .output()
    {
        if output.status.success() {
            let sha = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !sha.is_empty() {
                return Some(sha);
            }
        }
    }
    option_env!("DO_HARNESS_GIT_SHA").map(ToString::to_string)
}

#[cfg(test)]
mod tests;

/// Keep known secret values out of persisted command metadata as well as output.
fn redacted_argv(spec: &crate::config::SensorSpec) -> Vec<String> {
    let redactor = crate::redaction::Redactor::from_environment(&spec.redact_env);
    spec.argv.iter().map(|arg| redactor.text(arg)).collect()
}
