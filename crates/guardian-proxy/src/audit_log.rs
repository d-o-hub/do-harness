//! Tamper-evident audit log for proxy decisions — hash-chained JSONL.

#![forbid(unsafe_code)]

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::error::{GuardianError, Result};
use do_harness_types::{canonical_value, chain_hash};
use serde::{Deserialize, Serialize};

use crate::{ForwardDecision, McpLikeToolCall};

/// A single audit record persisted as JSONL.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AuditRecord {
    /// Monotonic sequence.
    pub seq: u64,
    /// Previous chain hash.
    pub prev_hash: String,
    /// Chain hash for this record.
    pub chain_hash: String,
    /// Unix millis.
    pub created_at: i64,
    /// Tool name.
    pub tool: String,
    /// Optional params.
    pub params: Option<serde_json::Value>,
    /// Caller attribute the transport supplied for policy evaluation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller: Option<String>,
    /// Decision outcome.
    pub decision: String,
    /// Human-readable reason on deny.
    pub reason: Option<String>,
    /// SHA-256 digest of the policy file in force when this decision was
    /// taken; `None` when no declarative policy was loaded. Binding the
    /// digest into the chain proves which policy produced the decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_sha256: Option<String>,
    /// Hash-payload version. [`CHAIN_VERSION`] binds `seq` and `created_at`
    /// into the chain; `None` marks a record written before that binding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_version: Option<u32>,
    /// Opaque id correlating every record and response of one request.
    ///
    /// It is a truncated digest, so the ledger holds no token, principal, or
    /// request id while an operator can still tie a client report to a line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
}

/// Current hash-payload version: binds `seq` and `created_at` into the chain.
pub const CHAIN_VERSION: u32 = 2;

impl AuditRecord {
    fn new(
        seq: u64,
        prev_hash: String,
        call: &McpLikeToolCall,
        decision: &ForwardDecision,
        policy_sha256: Option<&str>,
        correlation_id: Option<&str>,
    ) -> Result<Self> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
        let (decision_str, reason) = match decision {
            ForwardDecision::Allow => ("allow".to_string(), None),
            ForwardDecision::Deny { reason } => ("deny".to_string(), Some(reason.clone())),
        };
        let payload_for_hash = decision_payload(&DecisionPayload {
            tool: &call.tool,
            params: call.params.as_ref(),
            caller: call.caller.as_deref(),
            decision: &decision_str,
            reason: reason.as_deref(),
            policy_sha256,
            correlation_id,
            position: Some((seq, now)),
        });
        let canonical = canonical_value(&payload_for_hash)?;
        let hash = chain_hash(Some(&prev_hash), &canonical);
        Ok(Self {
            seq,
            prev_hash,
            chain_hash: hash,
            created_at: now,
            tool: call.tool.clone(),
            params: call.params.clone(),
            caller: call.caller.clone(),
            decision: decision_str,
            reason,
            policy_sha256: policy_sha256.map(str::to_string),
            chain_version: Some(CHAIN_VERSION),
            correlation_id: correlation_id.map(str::to_string),
        })
    }
}

/// The fields bound into a record's chain hash.
struct DecisionPayload<'a> {
    tool: &'a str,
    params: Option<&'a serde_json::Value>,
    caller: Option<&'a str>,
    decision: &'a str,
    reason: Option<&'a str>,
    policy_sha256: Option<&'a str>,
    correlation_id: Option<&'a str>,
    position: Option<(u64, i64)>,
}

/// Builds the canonical payload binding a decision to its tool call and to the
/// policy digest and correlation id when either is present.
///
/// Each optional key is omitted when its value is `None`, and the
/// `chain_version`/`seq`/`created_at` keys when `position` is `None`, so
/// records written before a binding keep verifying unchanged.
fn decision_payload(fields: &DecisionPayload<'_>) -> serde_json::Value {
    let mut payload = serde_json::Map::new();
    payload.insert(
        "tool".to_string(),
        serde_json::Value::String(fields.tool.to_string()),
    );
    payload.insert(
        "params".to_string(),
        fields.params.cloned().unwrap_or(serde_json::Value::Null),
    );
    payload.insert(
        "decision".to_string(),
        serde_json::Value::String(fields.decision.to_string()),
    );
    payload.insert(
        "reason".to_string(),
        fields.reason.map_or(serde_json::Value::Null, |r| {
            serde_json::Value::String(r.to_string())
        }),
    );
    for (key, value) in [
        ("caller", fields.caller),
        ("policy_sha256", fields.policy_sha256),
        ("correlation_id", fields.correlation_id),
    ] {
        if let Some(value) = value {
            payload.insert(
                key.to_string(),
                serde_json::Value::String(value.to_string()),
            );
        }
    }
    if let Some((seq, created_at)) = fields.position {
        payload.insert("chain_version".to_string(), CHAIN_VERSION.into());
        payload.insert("seq".to_string(), seq.into());
        payload.insert("created_at".to_string(), created_at.into());
    }
    serde_json::Value::Object(payload)
}

/// Recomputes `record`'s chain hash from its fields and `prev`.
///
/// `bound_seen` is set once a [`CHAIN_VERSION`] record is read; a legacy
/// record after that point, or an unknown version, is a downgrade and fails.
fn expected_hash(record: &AuditRecord, prev: &str, bound_seen: &mut bool) -> Result<String> {
    let position = match record.chain_version {
        None if !*bound_seen => None,
        Some(CHAIN_VERSION) => {
            *bound_seen = true;
            Some((record.seq, record.created_at))
        }
        _ => {
            return Err(GuardianError::Tampered {
                seq: i64::try_from(record.seq).unwrap_or(i64::MAX),
            });
        }
    };
    let payload = decision_payload(&DecisionPayload {
        tool: &record.tool,
        params: record.params.as_ref(),
        caller: record.caller.as_deref(),
        decision: &record.decision,
        reason: record.reason.as_deref(),
        policy_sha256: record.policy_sha256.as_deref(),
        correlation_id: record.correlation_id.as_deref(),
        position,
    });
    Ok(chain_hash(Some(prev), &canonical_value(&payload)?))
}

/// Reads the chain position through an already-open handle.
///
/// The handle must be opened for reading and appending. Reading through it
/// avoids re-opening the path, which Windows refuses while a write handle is
/// held; appends belong to the caller, which holds the exclusive lock across
/// this read and the write that follows it.
fn tail_from_handle(file: &mut std::fs::File, path: &Path) -> Result<tail::Tail> {
    tail::read_tail(file, path)
}

/// Interval between lock attempts while a deadline is pending.
const LOCK_POLL: std::time::Duration = std::time::Duration::from_millis(2);

/// Windows reports a denied `LockFileEx` as `ERROR_LOCK_VIOLATION` (os error
/// 33) rather than as `WouldBlock`; both spellings mean "another writer holds
/// the lock", and no Unix lock call returns 33.
const LOCK_BUSY_OS_ERROR: i32 = 33;

/// Whether a failed lock attempt means the file is held by another writer.
fn lock_is_busy(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::WouldBlock
        || error.raw_os_error() == Some(LOCK_BUSY_OS_ERROR)
}

/// Takes the exclusive lock, waiting until `deadline` when one is given.
///
/// Returns `false` when the deadline passed with the lock still held by another
/// writer; the caller has written nothing and holds no lock.
fn lock(file: &std::fs::File, path: &Path, deadline: Option<std::time::Instant>) -> Result<bool> {
    use fs2::FileExt as _;

    let io_err = |io: std::io::Error| GuardianError::AuditIo {
        path: path.display().to_string(),
        io,
    };
    let Some(deadline) = deadline else {
        file.lock_exclusive().map_err(io_err)?;
        return Ok(true);
    };
    loop {
        match fs2::FileExt::try_lock_exclusive(file) {
            Ok(()) => return Ok(true),
            Err(err) if lock_is_busy(&err) => {
                if std::time::Instant::now() >= deadline {
                    return Ok(false);
                }
                std::thread::sleep(LOCK_POLL);
            }
            Err(err) => return Err(io_err(err)),
        }
    }
}

/// Append-only audit log writer.
#[derive(Debug)]
pub struct AuditLog {
    path: PathBuf,
    next_seq: u64,
    prev_hash: String,
}

impl AuditLog {
    /// Opens or creates the audit log at `path`, recovering `next_seq` and `prev_hash` from existing file.
    ///
    /// # Errors
    ///
    /// Returns error if file cannot be read or is corrupt.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let (next_seq, prev_hash) = if path.exists() {
            let content = std::fs::read_to_string(&path).map_err(|io| GuardianError::AuditIo {
                path: path.display().to_string(),
                io,
            })?;
            let mut seq = 0u64;
            let mut prev = "GENESIS".to_string();
            let mut bound_seen = false;
            for line in content.lines().filter(|l| !l.trim().is_empty()) {
                let record: AuditRecord = serde_json::from_str(line)?;
                let expected = expected_hash(&record, &prev, &mut bound_seen)?;
                // Sequence numbers must be contiguous from 1, so a removed or
                // renumbered record breaks verification.
                let contiguous = seq.checked_add(1) == Some(record.seq);
                if expected != record.chain_hash || record.prev_hash != prev || !contiguous {
                    let seq_i64 = i64::try_from(record.seq).unwrap_or(i64::MAX);
                    return Err(GuardianError::Tampered { seq: seq_i64 });
                }
                seq = record.seq;
                prev.clone_from(&record.chain_hash);
            }
            let next = seq.checked_add(1).ok_or_else(|| GuardianError::AuditIo {
                path: path.display().to_string(),
                io: std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "audit sequence exhausted at u64::MAX",
                ),
            })?;
            (next, prev)
        } else {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|io| GuardianError::AuditIo {
                        path: parent.display().to_string(),
                        io,
                    })?;
                }
            }
            (1, "GENESIS".to_string())
        };
        Ok(Self {
            path,
            next_seq,
            prev_hash,
        })
    }

    /// Returns current sequence that will be used next.
    #[must_use]
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    /// Appends a decision record.
    ///
    /// The file is locked exclusively across processes and re-read under the
    /// lock, so concurrent proxy instances cannot fork `seq`/`prev_hash`; the
    /// write is `fsync`ed before the lock is released.
    ///
    /// # Errors
    ///
    /// Returns error if locking, serialization, or file append fails.
    pub fn append(
        &mut self,
        call: &McpLikeToolCall,
        decision: &ForwardDecision,
        policy_sha256: Option<&str>,
        correlation_id: Option<&str>,
    ) -> Result<AuditRecord> {
        self.append_within(call, decision, policy_sha256, correlation_id, None)?
            .ok_or_else(|| GuardianError::AuditIo {
                path: self.path.display().to_string(),
                io: std::io::Error::other("an append without a deadline released its lock"),
            })
    }

    /// Appends a decision record, waiting for the file lock until `deadline`.
    ///
    /// [`None`] waits indefinitely, which is what [`Self::append`] asks for.
    /// With a deadline the wait is bounded: another process holding the lock
    /// past it returns `Ok(None)` and nothing is written, so the caller never
    /// queues an append behind a stalled writer for longer than it chose. An
    /// absent record is not a record, and a later append must never be mistaken
    /// for this one.
    ///
    /// # Errors
    ///
    /// Returns error if locking, reading the tail, serialization, or the
    /// append itself fails.
    pub(crate) fn append_within(
        &mut self,
        call: &McpLikeToolCall,
        decision: &ForwardDecision,
        policy_sha256: Option<&str>,
        correlation_id: Option<&str>,
        deadline: Option<std::time::Instant>,
    ) -> Result<Option<AuditRecord>> {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&self.path)
            .map_err(|io| GuardianError::AuditIo {
                path: self.path.display().to_string(),
                io,
            })?;
        if !lock(&file, &self.path, deadline)? {
            return Ok(None);
        }

        // Read the tail through the handle already held: re-opening the path
        // while this write handle exists fails on Windows.
        let tail = match tail_from_handle(&mut file, &self.path) {
            Ok(tail) => tail,
            Err(err) => {
                let _ = fs2::FileExt::unlock(&file);
                return Err(err);
            }
        };
        let record = AuditRecord::new(
            tail.next_seq,
            tail.prev_hash,
            call,
            decision,
            policy_sha256,
            correlation_id,
        )?;
        let line = serde_json::to_string(&record)?;
        let io_err = |io: std::io::Error| GuardianError::AuditIo {
            path: self.path.display().to_string(),
            io,
        };
        // A final record with no terminator would concatenate two JSON objects
        // on one line, so the separator precedes this append. Appends land at
        // end-of-file whatever the tail read left in the cursor.
        let write_result = (|| {
            if tail.needs_separator {
                file.write_all(b"\n")?;
            }
            writeln!(file, "{line}")?;
            file.sync_all()
        })()
        .map_err(io_err);
        // Unlock on every path so a failure cannot wedge later writers.
        let _ = fs2::FileExt::unlock(&file);
        write_result?;

        self.next_seq = record.seq.checked_add(1).ok_or_else(|| {
            io_err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "audit sequence exhausted at u64::MAX",
            ))
        })?;
        self.prev_hash.clone_from(&record.chain_hash);
        Ok(Some(record))
    }

    /// Verifies the entire file's hash chain.
    ///
    /// # Errors
    ///
    /// Returns error if tampered.
    pub fn verify(path: impl AsRef<Path>) -> Result<()> {
        Self::open(path)?;
        Ok(())
    }

    /// Returns path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

mod tail;

#[cfg(test)]
mod tail_tests;

#[cfg(test)]
mod tests;
