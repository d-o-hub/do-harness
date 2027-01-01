//! Offline replay accepts only controller-selected observations. Never discover
//! evidence in a snapshot or interpret a verdict, reason or raw output as input.

use serde::Deserialize;

use super::super::agent_isolation::Policy;
use super::super::fixture::{FIXTURE_VERSION, validate_fixture};
use super::super::grading::{EvalCase, SkillEvals};
use super::super::identity::sha256_hex;
use super::{ARM, CompareReport, EXECUTOR, Execution, ResolvedSkill};

type Checked<T> = Result<T, &'static str>;
const MISSING: &str = "missing retained trial evidence (executor status and assertion inputs)";
const LIMIT: u64 = 4 * 1024 * 1024;

pub(super) struct Evidence(Checked<Vec<RetainedRun>>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RetainedRun {
    revision: String,
    skill: String,
    origin: String,
    subject_sha256: String,
    walkthrough_sha256: String,
    case_set_sha256: String,
    harness_version: String,
    policy_digest: String,
    executor: String,
    arm: String,
    trial: usize,
    status: Option<String>,
    cases: Vec<i64>,
    #[serde(default)]
    paths: Vec<Observation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    path_sha256: String,
    present: Option<bool>,
}

impl Evidence {
    // Read once, before any skill can execute. No automatic checkout-relative path.
    pub(super) async fn load() -> Self {
        Self(
            tokio::task::spawn_blocking(read_trials)
                .await
                .unwrap_or(Err("cannot load replay evidence")),
        )
    }

    fn trial(
        &self,
        revision: &str,
        skill: &ResolvedSkill,
        exec: &Execution,
    ) -> Checked<&RetainedRun> {
        let trials = self.0.as_ref().map_err(|reason| *reason)?;
        let mut matches = trials
            .iter()
            .filter(|t| t.revision == revision && t.skill == skill.name);
        let t = matches.next().ok_or("missing retained revision or skill")?;
        if matches.next().is_some() {
            return Err("duplicate retained trial");
        }
        if t.origin != skill.origin.as_str() || t.subject_sha256 != exec.subject_sha {
            return Err("incompatible skill origin or subject");
        }
        if t.walkthrough_sha256 != exec.walkthrough_sha || t.case_set_sha256 != exec.case_set_sha {
            return Err("incompatible retained grader identity");
        }
        if t.executor != EXECUTOR
            || t.arm != ARM
            || t.trial != 1
            || t.harness_version != env!("CARGO_PKG_VERSION")
            || t.policy_digest != Policy::trusted_local(&[]).digest
        {
            return Err("incompatible executor, policy, variant or trial");
        }
        if t.cases
            .iter()
            .any(|id| !exec.cases.iter().any(|case| case.id == *id))
        {
            return Err("retained case outside declared fixture");
        }
        match t.status.as_deref() {
            Some("ok" | "nonzero_exit") => Ok(t),
            None | Some("missing") => Err("missing executor status"),
            _ => Err("invalid or interrupted executor status"),
        }
    }

    pub(super) fn rescore(
        &self,
        report: &mut CompareReport,
        base: &ResolvedSkill,
        left: &mut Execution,
        right: &mut Execution,
    ) {
        let (Some(reviewed), Some(candidate)) = (&left.suite, &right.suite) else {
            report
                .inconclusive_reasons
                .push("missing replay fixture".into());
            return;
        };
        let reasons = &mut report.inconclusive_reasons;
        let mut reject = |reason: &str| reasons.push(format!("skill '{}': {reason}", base.name));
        let a = self.trial(&report.base.sha, base, left);
        let b = self.trial(&report.head.sha, base, right);
        let (Ok(a), Ok(b)) = (a, b) else {
            for (side, result) in [("base", a), ("head", b)] {
                if let Err(reason) = result {
                    reject(&format!("{side}: {reason}"));
                }
            }
            return;
        };
        if left.walkthrough_sha != right.walkthrough_sha
            || left.walkthrough_sha == sha256_hex(b"absent")
            || !eligible(reviewed)
            || !eligible(candidate)
        {
            reject("incompatible walkthrough or fixture inputs");
            return;
        }
        if left.cases.len() != right.cases.len()
            || left
                .cases
                .iter()
                .any(|c| !right.cases.iter().any(|d| d.id == c.id))
        {
            reject("different case sets: missing case pair");
        }
        for (case, reading) in reviewed.evals.iter().zip(&mut left.cases) {
            let Some(other) = candidate.evals.iter().find(|c| c.id == case.id) else {
                continue;
            };
            if case.prompt != other.prompt
                || case.files != other.files
                || case.kind != other.kind
                || case.dim != other.dim
            {
                reject(&format!("case {}: incompatible task inputs", case.id));
                continue;
            }
            let Some(peer) = right.cases.iter_mut().find(|c| c.id == case.id) else {
                continue;
            };
            for (side, trial, result) in [("base", a, reading), ("head", b, peer)] {
                match trial.score(case) {
                    Ok(passed) => {
                        result.passed = Some(passed);
                        result.unmeasured = None;
                    }
                    Err(reason) => reject(&format!("{side} case {}: {reason}", case.id)),
                }
            }
        }
    }
}

fn eligible(suite: &SkillEvals) -> bool {
    suite.fixture_version == FIXTURE_VERSION
        && suite.agent_inputs.is_empty()
        && validate_fixture(suite).is_ok()
}

impl RetainedRun {
    fn score(&self, case: &EvalCase) -> Checked<bool> {
        match self.cases.iter().filter(|&&id| id == case.id).count() {
            0 => return Err("missing retained case"),
            1 => (),
            _ => return Err("duplicate retained case"),
        }
        let mut required = false;
        let mut passed = self.status.as_deref() == Some("ok");
        for spec in &case.assertions {
            if !case.requires(spec) || !crate::eval_assert::is_graded(spec) {
                continue;
            }
            required = true;
            if spec.starts_with("walk:") {
                continue;
            }
            let (kind, path) = spec.split_once(':').ok_or("invalid assertion")?;
            if !matches!(kind, "exists" | "absent") || path.is_empty() {
                return Err("required assertion input not retained");
            }
            let digest = sha256_hex(path.as_bytes());
            let mut facts = self.paths.iter().filter(|p| p.path_sha256 == digest);
            let fact = facts.next().ok_or("missing required path observation")?;
            if facts.next().is_some() {
                return Err("duplicate path observation");
            }
            passed &=
                fact.present.ok_or("redacted required path observation")? == (kind == "exists");
        }
        required
            .then_some(passed)
            .ok_or("no required graded assertions")
    }
}

fn read_trials() -> Checked<Vec<RetainedRun>> {
    use std::io::Read;
    let path = std::path::PathBuf::from(std::env::var_os("DO_HARNESS_EVAL_REPLAY").ok_or(MISSING)?);
    if !path.is_absolute() {
        return Err("replay evidence requires an absolute path");
    }
    if !path.is_file() {
        return Err("missing replay evidence file");
    }
    let file = std::fs::File::open(path).map_err(|_| "unreadable replay evidence")?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "unreadable replay evidence")?;
    if bytes.len() as u64 > LIMIT {
        return Err("oversized replay evidence");
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid or incomplete replay evidence")
}
