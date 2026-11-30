//! `do-harness timeline --capture`: run one attempt and bind it to a session.
//!
//! The producer is native on purpose. A shell or Python wrapper would have to
//! re-implement the verification entry point (selection, evidence destination,
//! task attribution, status projection) and would drift from it; here the run
//! goes through [`crate::verify::run`] with a typed [`VerifyOpts`], and the
//! binding is written only for the artifact that run actually produced.
//!
//! A capture is *attribution*, never evidence authority: the sidecar names the
//! exact artifact digest, the workspace, the task and the session, and the
//! renderer treats a mismatch as a conflict rather than as a link.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use serde_json::json;
use sha2::Digest as _;

use crate::CliError;
use crate::sensors::VerifyOpts;

/// Capture-side failure: a usage/config error, which exits 2.
fn usage(error: impl Into<anyhow::Error>) -> CliError {
    CliError::Usage(error.into())
}

/// Managed directory holding one subdirectory per captured attempt.
const TIMELINE_DIR: &str = ".do-harness/timeline";
/// Attempt-id collisions are resolved by retrying a fresh name this many times.
const ATTEMPT_ATTEMPTS: usize = 8;

/// Captures one verification attempt for an explicit agent session.
///
/// # Errors
///
/// Returns a usage error for an invalid identifier or signal set, the
/// verification failure for a red attempt (the attempt is still captured and
/// printed), and an error when the run wrote no artifact — in that case no
/// binding is written, because there is nothing to bind.
pub async fn run(
    root: &Path,
    client: &str,
    session: &str,
    set: &str,
    task: Option<i64>,
) -> std::result::Result<(), CliError> {
    if !super::session::valid_id(client) {
        return Err(usage(anyhow::anyhow!(
            "client namespace must be 1–128 ASCII letters, digits, dots, underscores, hyphens, or colons"
        )));
    }
    if !super::session::valid_id(session) {
        return Err(usage(anyhow::anyhow!(
            "session id must be 1–128 ASCII letters, digits, dots, underscores, hyphens, or colons"
        )));
    }
    if set.trim().is_empty() {
        return Err(usage(anyhow::anyhow!("capture needs a non-empty --set")));
    }
    if task.is_some_and(|task| task <= 0) {
        return Err(usage(anyhow::anyhow!(
            "capture --task must be a positive task id"
        )));
    }
    let (directory, evidence) = create_attempt(root).map_err(usage)?;
    let attempt_id = directory
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or_else(|| usage(anyhow::anyhow!("attempt directory has no UTF-8 name")))?
        .to_owned();

    // Recording is deliberately off: attribution is not a beat write, and a
    // capture must not mutate task evidence as a side effect. `raw_task` is set
    // so the evidence artifact carries the task id, which is what the sidecar
    // validates against.
    let opts = VerifyOpts {
        set: Some(set.to_owned()),
        evidence: Some(evidence.clone()),
        task,
        raw_task: task.map(|id| id.to_string()),
        ..VerifyOpts::default()
    };
    let outcome = crate::verify::run(root, opts).await;

    if !evidence.is_file() {
        // A verification that produced no artifact proves nothing about this
        // attempt, so there is nothing a session may be linked to.
        let _ = std::fs::remove_dir_all(&directory);
        return match outcome {
            Ok(()) => Err(usage(anyhow::anyhow!(
                "verification wrote no evidence artifact; no session binding recorded"
            ))),
            Err(error) => Err(error),
        };
    }

    let bytes = std::fs::read(&evidence)
        .with_context(|| format!("read {}", evidence.display()))
        .map_err(usage)?;
    let document: crate::evidence::EvidenceDocument = serde_json::from_slice(&bytes)
        .with_context(|| format!("invalid evidence artifact {}", evidence.display()))
        .map_err(usage)?;
    if document.signal_set.as_deref() != Some(set) {
        return Err(usage(anyhow::anyhow!(
            "evidence artifact names signal set {} instead of {set}",
            document.signal_set.as_deref().unwrap_or("none")
        )));
    }
    if document.task_id != task {
        return Err(usage(anyhow::anyhow!(
            "evidence artifact names task {} instead of {}",
            document
                .task_id
                .map_or_else(|| "none".to_owned(), |id| id.to_string()),
            task.map_or_else(|| "none".to_owned(), |id| id.to_string())
        )));
    }
    let digest = format!("sha256:{}", hex::encode(sha2::Sha256::digest(&bytes)));
    let sidecar = sidecar_path(&evidence);
    let binding = json!({
        "schema_version": 1,
        "client": client,
        "session_id": session,
        "attempt_id": attempt_id,
        "evidence_sha256": digest,
        "workspace": document.root,
        "task_id": task,
    });
    // The status projection is captured before the binding is written: a capture
    // that fails here must leave an *unlinked* attempt, never a sidecar naming an
    // attempt the command reported as failed.
    capture_status(root, set, &evidence, &directory)
        .await
        .map_err(usage)?;
    let mut encoded = serde_json::to_vec_pretty(&binding).map_err(usage)?;
    encoded.push(b'\n');
    crate::managed_path::write_atomic(&sidecar, &encoded)
        .with_context(|| format!("write {}", sidecar.display()))
        .map_err(usage)?;
    // The evidence artifact is the render input and the sidecar's name is
    // derived from it (`<artifact>.session.json`), so the artifact is what an
    // operator needs on stdout — not a path they would have to strip.
    println!("{}", evidence.display());
    // A red attempt is still a captured attempt: report the verification verdict
    // so the caller's exit code keeps its meaning.
    outcome
}

/// Writes the `status --format json` projection beside the evidence artifact.
///
/// The projection is captured even when it is red or stale: the timeline reads
/// freshness from it, and a red attempt is exactly what a triage study needs.
async fn capture_status(
    root: &Path,
    set: &str,
    evidence: &Path,
    directory: &Path,
) -> anyhow::Result<()> {
    // The raw policy bytes, not just the parsed config: the agreement check
    // recomputes the artifact's policy fingerprint from them, so passing `None`
    // would record a snapshot that reads as stale the moment it is written.
    let (cfg, config_bytes) = crate::config::load_raw(root, None).await?;
    let report = crate::status::status_report(
        root,
        &cfg,
        config_bytes.as_deref(),
        Some(set),
        Some(evidence),
        None,
    )?;
    let mut encoded = crate::report::json_pretty(&report)?.into_bytes();
    encoded.push(b'\n');
    crate::managed_path::write_atomic(&directory.join("status.json"), &encoded)
        .with_context(|| format!("write status snapshot in {}", directory.display()))
}

/// Allocates a unique attempt directory under the managed timeline root.
fn create_attempt(root: &Path) -> anyhow::Result<(PathBuf, PathBuf)> {
    let base = root.join(TIMELINE_DIR);
    std::fs::create_dir_all(&base).with_context(|| format!("create {}", base.display()))?;
    // Containment and symlink rejection for the managed tree, before any write.
    let base = crate::managed_path::within(root, &base)?;
    for salt in 0..ATTEMPT_ATTEMPTS {
        let directory = base.join(attempt_id(salt));
        match std::fs::create_dir(&directory) {
            Ok(()) => {
                let evidence = directory.join("evidence.json");
                let evidence = crate::managed_path::evidence_path(root, &evidence)?;
                return Ok((directory, evidence));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(error).with_context(|| format!("create {}", directory.display()));
            }
        }
    }
    bail!("could not allocate a unique timeline attempt directory")
}

/// A collision-resistant attempt name: nanoseconds, pid, and a retry salt.
///
/// Hex and hyphens only, so it is also a valid session identifier and a safe
/// path component on every supported filesystem.
fn attempt_id(salt: usize) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("{nanos:032x}-{:08x}-{salt:02x}", std::process::id())
}

/// `<evidence>.session.json`, the sibling the renderer reads.
fn sidecar_path(evidence: &Path) -> PathBuf {
    let mut sidecar = evidence.as_os_str().to_os_string();
    sidecar.push(".session.json");
    PathBuf::from(sidecar)
}
