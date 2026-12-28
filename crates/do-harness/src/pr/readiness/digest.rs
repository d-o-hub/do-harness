//! Digests over the classified snapshot.
//!
//! Split from [`super::receipt`] so the receipt's sealing logic and the
//! canonical hashing it depends on stay separately readable.

use sha2::{Digest, Sha256};

use super::model::{CheckSummary, ConversationSummary, FindingsSummary};

/// Lowercase hex sha256 of `bytes`.
#[must_use]
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Feeds one `name=value\n` pair into `hasher`.
pub(super) fn hash_field(hasher: &mut Sha256, name: &str, value: &str) {
    hasher.update(name.as_bytes());
    hasher.update(b"=");
    hasher.update(value.as_bytes());
    hasher.update(b"\n");
}

/// Digest of the classified check set, stable across JSON field ordering.
#[must_use]
pub(super) fn checks_digest(checks: &CheckSummary) -> String {
    let mut hasher = Sha256::new();
    hash_field(&mut hasher, "head", &checks.head_sha);
    hash_field(&mut hasher, "verdict", &checks.verdict);
    for entry in &checks.entries {
        hash_field(
            &mut hasher,
            "entry",
            &format!(
                "{}|{}|{}|{}|{}",
                entry.name,
                entry.source,
                entry.state,
                entry.conclusion.as_deref().unwrap_or("-"),
                entry.verdict.as_str()
            ),
        );
    }
    sha256_hex(&hasher.finalize())
}

/// Digest of the conversation inventory plus its triage residue.
#[must_use]
pub(super) fn conversations_digest(conversations: &ConversationSummary) -> String {
    let mut hasher = Sha256::new();
    hash_field(
        &mut hasher,
        "inventory",
        &conversations.conversation_inventory_digest,
    );
    hash_field(
        &mut hasher,
        "review_decision",
        conversations.review_decision.as_deref().unwrap_or("-"),
    );
    for item in &conversations.needs_triage {
        hash_field(&mut hasher, "triage", &item.item_ref);
    }
    sha256_hex(&hasher.finalize())
}

/// Digest of the classified findings.
#[must_use]
pub(super) fn findings_digest(findings: &FindingsSummary) -> String {
    let mut hasher = Sha256::new();
    hash_field(&mut hasher, "digest", &findings.digest);
    hash_field(
        &mut hasher,
        "base_verified",
        &findings.base_verified.to_string(),
    );
    sha256_hex(&hasher.finalize())
}
