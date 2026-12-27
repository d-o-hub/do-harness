//! Comparison identity for recorded eval runs (#878).
//!
//! A pass rate is only a measurement when the conditions that produced it are
//! known. Two runs differ in more ways than the skill under test: a grader edit,
//! a swapped executor, a wider isolation policy, a different model, a new
//! harness version, or a different trial/lift protocol all move the number. The
//! history used to keep the score and drop those conditions, so "0.90 then 0.85"
//! could not be told apart from an executor swap.
//!
//! Every run now records a versioned, canonical JSON document describing those
//! inputs plus a digest over it. Two runs are comparable exactly when the
//! digests match; otherwise the comparison names the fields that differ. What is
//! graded — the skill's own guidance content — is hashed separately as
//! [`Identity::subject`], because editing the skill is the change a comparison
//! is supposed to measure, not an obstacle to it.
//!
//! Nothing secret is recorded. The executor is the hash the report already
//! carries, credentials are names and never values, the model is a declared
//! label, and no command line, environment value or path enters the document.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use do_harness_types::EvalMode;
use sha2::{Digest, Sha256};

use crate::eval_integrity::GraderHashes;

use super::grading::SkillReport;

/// Schema version of the identity document this binary writes.
///
/// Bumped when a field is added, removed, or changes meaning: a digest written
/// under one version is not comparable with another, so mixing them must be
/// visible rather than silently unequal.
pub(in crate::eval) const IDENTITY_VERSION: u32 = 1;

/// Label recorded for an agent run whose model the caller did not declare.
pub(in crate::eval) const UNDECLARED_MODEL: &str = "undeclared";
/// Label recorded for a run that involves no model at all.
pub(in crate::eval) const NO_MODEL: &str = "none";

/// Largest guidance file hashed for the subject digest.
///
/// A skill that ships a megabyte of prose is not comparable evidence, and
/// reading an unbounded file into memory to hash it is a defect; the walker
/// names the file instead.
const MAX_GUIDANCE_BYTES: u64 = 1024 * 1024;

/// Declared inputs one run's pass rate may be compared under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::eval) struct Identity {
    /// Canonical, sorted-key JSON document.
    pub(in crate::eval) json: String,
    /// SHA-256 over [`Identity::json`]; the equality key of two runs.
    pub(in crate::eval) digest: String,
    /// SHA-256 over the graded subject's own guidance content.
    pub(in crate::eval) subject: String,
}

impl Identity {
    /// The record this identity persists as.
    #[must_use]
    pub(in crate::eval) fn record(&self) -> do_harness_db::NewRunIdentity<'_> {
        do_harness_db::NewRunIdentity {
            version: IDENTITY_VERSION,
            digest: &self.digest,
            json: &self.json,
            subject_digest: &self.subject,
        }
    }
}

/// The model label a run records, from the caller's declaration.
///
/// A deterministic walkthrough runs no model, so it records [`NO_MODEL`]; an
/// agent run without `--agent-model` records [`UNDECLARED_MODEL`] rather than
/// inferring one from the command line.
#[must_use]
pub(in crate::eval) fn model_label(mode: EvalMode, declared: Option<&str>) -> &str {
    match (mode, declared) {
        (EvalMode::Deterministic, _) => NO_MODEL,
        (EvalMode::Agent, Some(name)) => name,
        (EvalMode::Agent, None) => UNDECLARED_MODEL,
    }
}

/// Builds the identity of one run from the report it produced and its graders.
///
/// `lift` is the declared lift protocol (`measured` or `disabled`), not its
/// outcome: a baseline that failed to measure is an evidence problem the
/// comparison reports separately, not a different protocol.
///
/// # Errors
///
/// Returns an error when the subject's guidance cannot be read or exceeds
/// [`MAX_GUIDANCE_BYTES`].
pub(in crate::eval) async fn build(
    skill_dir: &Path,
    graders: &GraderHashes,
    report: &SkillReport,
    model: &str,
    lift: &str,
) -> Result<Identity> {
    let subject = subject_digest(skill_dir).await?;
    let fixture = report.fixture_inputs.as_ref();
    let policy = &report.isolation;
    let mut document: BTreeMap<&str, serde_json::Value> = BTreeMap::new();
    document.insert("schema", serde_json::json!(IDENTITY_VERSION));
    document.insert("mode", serde_json::json!(report.mode.as_str()));
    document.insert(
        "harness",
        serde_json::json!({"version": crate::version::VersionInfo::current().version}),
    );
    document.insert(
        "grader",
        serde_json::json!({
            "walkthrough_sha": graders.walkthrough_sha,
            "specs_sha": graders.specs_sha,
        }),
    );
    document.insert(
        "fixture",
        serde_json::json!({
            "version": fixture.map(|inputs| inputs.version),
            "source": fixture.map(|inputs| inputs.source),
            "declared": fixture.map(|inputs| inputs.declared),
        }),
    );
    document.insert(
        "executor",
        serde_json::json!({
            "identity": policy.executor,
            "requested": policy.requested,
            "effective": policy.effective,
            "network": policy.network,
            "credentials": policy.credentials,
            "policy_digest": policy.digest,
        }),
    );
    document.insert("agent", serde_json::json!({"model": model}));
    document.insert(
        "protocol",
        serde_json::json!({
            "trials": report.trials.requested,
            "lift": lift,
        }),
    );
    let json = serde_json::to_string(&document).context("identity document is not serializable")?;
    Ok(Identity {
        digest: sha256_hex(json.as_bytes()),
        subject,
        json,
    })
}

/// SHA-256 over the graded subject's guidance: `SKILL.md` plus every file under
/// `references/`, in sorted path order.
///
/// `evals/` is the grader's own tree and is already covered by the grader
/// hashes, so it is excluded here: a fixture edit is a different change from a
/// guidance edit and must not be conflated with it.
///
/// # Errors
///
/// Returns an error when a guidance file cannot be read or exceeds
/// [`MAX_GUIDANCE_BYTES`].
pub(in crate::eval) async fn subject_digest(skill_dir: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    let entry = skill_dir.join("SKILL.md");
    hash_guidance(&mut hasher, skill_dir, &entry).await?;
    let references = skill_dir.join("references");
    let mut files = Vec::new();
    collect_files(&references, &mut files).await?;
    files.sort();
    for file in files {
        hash_guidance(&mut hasher, skill_dir, &file).await?;
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Adds one guidance file to the running digest, named relative to the skill.
async fn hash_guidance(hasher: &mut Sha256, skill_dir: &Path, file: &Path) -> Result<()> {
    let metadata = match tokio::fs::metadata(file).await {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            hasher.update(b"absent");
            return Ok(());
        }
        Err(error) => {
            return Err(error).with_context(|| format!("cannot stat guidance {}", file.display()));
        }
    };
    if metadata.len() > MAX_GUIDANCE_BYTES {
        anyhow::bail!(
            "guidance file {} is {} bytes, above the {MAX_GUIDANCE_BYTES}-byte ceiling",
            file.display(),
            metadata.len()
        );
    }
    let relative = file.strip_prefix(skill_dir).unwrap_or(file);
    let name = relative.to_string_lossy().replace('\\', "/");
    let bytes = tokio::fs::read(file)
        .await
        .with_context(|| format!("cannot read guidance {}", file.display()))?;
    hasher.update(name.as_bytes());
    hasher.update([0]);
    hasher.update(&bytes);
    hasher.update([0]);
    Ok(())
}

/// Collects the files under `dir`, recursively; a missing directory is empty.
async fn collect_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", dir.display()));
        }
    };
    while let Some(entry) = entries
        .next_entry()
        .await
        .with_context(|| format!("cannot read an entry of {}", dir.display()))?
    {
        let file_type = entry
            .file_type()
            .await
            .with_context(|| format!("cannot stat {}", entry.path().display()))?;
        if file_type.is_dir() {
            Box::pin(collect_files(&entry.path(), out)).await?;
        } else if file_type.is_file() {
            out.push(entry.path());
        }
    }
    Ok(())
}

/// Lowercase hex of the SHA-256 digest of `bytes`.
pub(in crate::eval) fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[cfg(test)]
#[path = "identity_tests.rs"]
mod tests;
