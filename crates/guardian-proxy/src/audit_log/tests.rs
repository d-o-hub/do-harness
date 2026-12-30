#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use serde_json::json;

use crate::{ForwardDecision, McpLikeToolCall};

#[test]
fn test_audit_append_and_verify_chain() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    assert_eq!(log.next_seq(), 1);

    let call = McpLikeToolCall::new("data.read", Some(json!({"path":"/tmp/x"})));
    let r1 = log
        .append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    assert_eq!(r1.seq, 1);
    assert_eq!(r1.prev_hash, "GENESIS");

    let call2 = McpLikeToolCall::new("shell.exec", None);
    let r2 = log
        .append(
            &call2,
            &ForwardDecision::Deny {
                reason: "denied".to_string(),
            },
            None,
            None,
        )
        .expect("append");
    assert_eq!(r2.seq, 2);
    assert_eq!(r2.prev_hash, r1.chain_hash);

    // Verify chain loads correctly.
    AuditLog::verify(&path).expect("verify");
    let log2 = AuditLog::open(&path).expect("reopen");
    assert_eq!(log2.next_seq(), 3);
}

/// Audit records are a stability contract: unknown fields are rejected.
#[test]
fn test_audit_record_rejects_unknown_fields() {
    let record = r#"{"seq":1,"prev_hash":"GENESIS","chain_hash":"x",
         "created_at":0,"tool":"t","params":null,"decision":"allow",
         "reason":null,"bogus":true}"#;
    assert!(serde_json::from_str::<AuditRecord>(record).is_err());
}

#[test]
fn test_audit_tamper_detection() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", Some(json!({"path":"/tmp/x"})));
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");

    // Tamper file.
    let mut content = std::fs::read_to_string(&path).expect("read");
    content = content.replace("data.read", "tampered");
    std::fs::write(&path, content).expect("write");

    let err = AuditLog::open(&path).expect_err("should fail on tamper");
    assert!(err.to_string().contains("tamper"));
}

#[test]
fn test_chain_hash_genesis() {
    let h1 = chain_hash(None, r#"{"a":1}"#);
    let h2 = chain_hash(Some("GENESIS"), r#"{"a":1}"#);
    assert_eq!(h1, h2);
    let h3 = chain_hash(Some(&h1), r#"{"a":1}"#);
    assert_ne!(h1, h3);
}

/// Two writers (simulating two proxy processes) share one chain: the
/// second append re-reads the tail under the lock instead of forking seq.
#[test]
fn test_two_writers_share_chain() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut first = AuditLog::open(&path).expect("first open");
    let mut second = AuditLog::open(&path).expect("second open");
    let call = McpLikeToolCall::new("data.read", None);

    let r1 = first
        .append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    let r2 = second
        .append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    assert_eq!(r1.seq, 1);
    assert_eq!(r2.seq, 2);
    assert_eq!(r2.prev_hash, r1.chain_hash);

    AuditLog::verify(&path).expect("chain intact");
    let reopened = AuditLog::open(&path).expect("reopen");
    assert_eq!(reopened.next_seq(), 3);
}

/// Policy digest binding: records carry the digest and verify; the
/// chain binds to it, so altering the recorded digest breaks it.
#[test]
fn test_audit_binds_policy_digest() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", None);
    let record = log
        .append(&call, &ForwardDecision::Allow, Some("abc123"), None)
        .expect("append");
    assert_eq!(record.policy_sha256.as_deref(), Some("abc123"));
    assert!(
        std::fs::read_to_string(&path)
            .expect("read")
            .contains("policy_sha256")
    );
    AuditLog::verify(&path).expect("verify");

    let content = std::fs::read_to_string(&path)
        .expect("read")
        .replace("abc123", "def456");
    std::fs::write(&path, content).expect("write");
    let err = AuditLog::open(&path).expect_err("tampered digest");
    assert!(err.to_string().contains("tamper"));
}

#[test]
fn test_audit_binds_policy_caller() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", None).with_caller(Some("ci-runner".into()));
    let record = log
        .append(&call, &ForwardDecision::Allow, Some("abc123"), None)
        .expect("append");
    assert_eq!(record.caller.as_deref(), Some("ci-runner"));
    AuditLog::verify(&path).expect("verify");
    let content = std::fs::read_to_string(&path)
        .expect("read")
        .replace("ci-runner", "operator");
    std::fs::write(&path, content).expect("write");
    assert!(AuditLog::verify(&path).is_err());
}

/// Records written before policy binding (no `policy_sha256` field)
/// keep verifying unchanged: the digest key is omitted from the hash
/// payload, not emitted as null.
#[test]
fn test_audit_legacy_records_verify_without_digest() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let payload = serde_json::json!({
        "tool": "t",
        "params": null,
        "decision": "allow",
        "reason": null,
    });
    let canonical = canonical_value(&payload).expect("canonical");
    let hash = chain_hash(Some("GENESIS"), &canonical);
    let line = format!(
        r#"{{"seq":1,"prev_hash":"GENESIS","chain_hash":"{hash}","created_at":0,"tool":"t","params":null,"decision":"allow","reason":null}}"#
    );
    std::fs::write(&path, format!("{line}\n")).expect("write");
    AuditLog::verify(&path).expect("legacy chain verifies");
    let log = AuditLog::open(&path).expect("open");
    assert_eq!(log.next_seq(), 2);
}

fn two_record_log(dir: &tempfile::TempDir) -> std::path::PathBuf {
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", None);
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    path
}

/// Rewrites the record at `index` through `edit`, keeping its stored hash.
fn edit_record(path: &std::path::Path, index: usize, edit: impl FnOnce(&mut serde_json::Value)) {
    let content = std::fs::read_to_string(path).expect("read");
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    let mut value: serde_json::Value = serde_json::from_str(&lines[index]).expect("json");
    edit(&mut value);
    lines[index] = value.to_string();
    std::fs::write(path, lines.join("\n") + "\n").expect("write");
}

#[test]
fn test_audit_binds_seq_and_timestamp() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = two_record_log(&dir);
    let record: AuditRecord = serde_json::from_str(
        std::fs::read_to_string(&path)
            .expect("read")
            .lines()
            .next()
            .expect("line"),
    )
    .expect("record");
    assert_eq!(record.chain_version, Some(CHAIN_VERSION));
    AuditLog::verify(&path).expect("intact");

    edit_record(&path, 0, |v| v["created_at"] = json!(1));
    assert!(
        AuditLog::verify(&path).is_err(),
        "edited timestamp verified"
    );

    let dir = tempfile::tempdir().expect("tempdir");
    let path = two_record_log(&dir);
    edit_record(&path, 1, |v| v["seq"] = json!(9));
    assert!(AuditLog::verify(&path).is_err(), "renumbered seq verified");
}

/// Stripping the version and recomputing a legacy hash cannot launder an
/// edit once a bound record has been seen.
#[test]
fn test_audit_rejects_downgrade_after_bound_record() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = two_record_log(&dir);
    let first: AuditRecord = serde_json::from_str(
        std::fs::read_to_string(&path)
            .expect("read")
            .lines()
            .next()
            .expect("line"),
    )
    .expect("record");
    let legacy = serde_json::json!({
        "tool": "data.read", "params": null, "decision": "allow", "reason": null,
    });
    let legacy_hash = chain_hash(
        Some(&first.chain_hash),
        &canonical_value(&legacy).expect("canonical"),
    );
    edit_record(&path, 1, |v| {
        v.as_object_mut().expect("object").remove("chain_version");
        v["chain_hash"] = json!(legacy_hash);
    });
    assert!(
        AuditLog::verify(&path).is_err(),
        "downgraded record verified"
    );
}

#[test]
fn test_audit_rejects_non_contiguous_seq() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let payload = serde_json::json!({
        "tool": "t", "params": null, "decision": "allow", "reason": null,
    });
    let hash = chain_hash(
        Some("GENESIS"),
        &canonical_value(&payload).expect("canonical"),
    );
    let line = format!(
        r#"{{"seq":5,"prev_hash":"GENESIS","chain_hash":"{hash}","created_at":0,"tool":"t","params":null,"decision":"allow","reason":null}}"#
    );
    std::fs::write(&path, format!("{line}\n")).expect("write");
    assert!(AuditLog::verify(&path).is_err(), "seq gap verified");
}

/// A pre-binding log keeps verifying after new, bound records are appended.
#[test]
fn test_audit_legacy_log_accepts_bound_appends() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let payload = serde_json::json!({
        "tool": "t", "params": null, "decision": "allow", "reason": null,
    });
    let hash = chain_hash(
        Some("GENESIS"),
        &canonical_value(&payload).expect("canonical"),
    );
    let line = format!(
        r#"{{"seq":1,"prev_hash":"GENESIS","chain_hash":"{hash}","created_at":0,"tool":"t","params":null,"decision":"allow","reason":null}}"#
    );
    std::fs::write(&path, format!("{line}\n")).expect("write");
    let mut log = AuditLog::open(&path).expect("open");
    let record = log
        .append(
            &McpLikeToolCall::new("t", None),
            &ForwardDecision::Allow,
            None,
            None,
        )
        .expect("append");
    assert_eq!(record.seq, 2);
    AuditLog::verify(&path).expect("mixed chain verifies");
}
