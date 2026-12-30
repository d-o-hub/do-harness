//! Grant tokens: signing, verification, and the shared key file.
//!
//! A token is `v1.<hex payload>.<hex HMAC-SHA256>`, where the MAC covers
//! `v1.<hex payload>` byte for byte. Signing over the encoded payload rather
//! than a re-serialized value is what keeps the two sides in agreement without
//! a canonical-JSON dependency.

#![forbid(unsafe_code)]

use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{GuardianError, Result};

use super::{GRANT_EXPIRED, GRANT_MALFORMED, GRANT_TOKEN_VERSION, GRANT_UNVERIFIED, GrantOutcome};

/// Bytes in an HMAC-SHA256 digest.
const MAC_BYTES: usize = 32;

/// HMAC block size, in bytes.
const HMAC_BLOCK_BYTES: usize = 64;

/// Inner HMAC pad byte.
const HMAC_INNER_PAD: u8 = 0x36;

/// Outer HMAC pad byte.
const HMAC_OUTER_PAD: u8 = 0x5c;

/// A grant issued by the orchestrator for one request scope.
///
/// The signing key never travels in the grant; it is shared through
/// `grant_key_file`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    /// Verified principal the grant was issued to.
    pub principal: String,
    /// Opaque id of the request this grant belongs to.
    pub request_id: String,
    /// Action the grant authorizes.
    pub action: String,
    /// Repository the grant is scoped to.
    pub repository: String,
    /// Resource (for a merge: the pull request) the grant is scoped to.
    pub resource: String,
    /// Approved revision, for a revision-sensitive action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// Unix seconds after which the grant is no longer valid.
    pub expires_at: i64,
}

impl Grant {
    /// Checks everything a signature does not prove: well-formed fields and an
    /// expiry still ahead of `now`. A grant valid until `t` is expired at `t`.
    ///
    /// # Errors
    ///
    /// Returns [`GRANT_MALFORMED`] for an empty field, or [`GRANT_EXPIRED`] at
    /// or past the expiry.
    pub fn check(&self, now: i64) -> std::result::Result<(), &'static str> {
        let required = [
            &self.principal,
            &self.request_id,
            &self.action,
            &self.repository,
            &self.resource,
        ];
        if required.iter().any(|field| field.trim().is_empty())
            || self
                .revision
                .as_ref()
                .is_some_and(|revision| revision.trim().is_empty())
        {
            return Err(GRANT_MALFORMED);
        }
        if now >= self.expires_at {
            return Err(GRANT_EXPIRED);
        }
        Ok(())
    }

    /// Signs this grant with `key`, producing the token a request carries.
    ///
    /// # Errors
    ///
    /// Returns an error when the grant cannot be serialized.
    pub fn sign(&self, key: &[u8]) -> Result<String> {
        let payload = hex::encode(serde_json::to_vec(self)?);
        let signed = format!("{GRANT_TOKEN_VERSION}.{payload}");
        let mac = hex::encode(hmac_sha256(key, signed.as_bytes()));
        Ok(format!("{signed}.{mac}"))
    }
}

/// Reads a shared key file, trimmed of surrounding whitespace.
///
/// The trim is part of the contract, not a convenience: a secret mounted with a
/// trailing newline must sign and verify the same bytes on both sides. A
/// signing integration reads the key through this function for the same reason.
///
/// # Errors
///
/// Returns an error when the file cannot be read.
pub fn read_key_file(path: &Path) -> Result<Vec<u8>> {
    let raw = std::fs::read(path).map_err(|err| {
        GuardianError::Config(format!("grant_key_file '{}': {err}", path.display()))
    })?;
    Ok(trim_ascii(&raw))
}

/// Parses and verifies one grant token.
///
/// The signature is checked before the payload is parsed, so an unauthenticated
/// body never reaches the JSON parser.
pub(super) fn verify_token(token: &str, key: &[u8], now: i64) -> GrantOutcome {
    let mut parts = token.split('.');
    let (Some(version), Some(payload), Some(mac)) = (parts.next(), parts.next(), parts.next())
    else {
        return GrantOutcome::Rejected(GRANT_MALFORMED);
    };
    if parts.next().is_some() || version != GRANT_TOKEN_VERSION {
        return GrantOutcome::Rejected(GRANT_MALFORMED);
    }
    let (Ok(payload_bytes), Ok(mac_bytes)) = (hex::decode(payload), hex::decode(mac)) else {
        return GrantOutcome::Rejected(GRANT_MALFORMED);
    };
    let signed = format!("{version}.{payload}");
    if !constant_time_eq(&mac_bytes, &hmac_sha256(key, signed.as_bytes())) {
        return GrantOutcome::Rejected(GRANT_UNVERIFIED);
    }
    match serde_json::from_slice::<Grant>(&payload_bytes) {
        Ok(grant) => match grant.check(now) {
            Ok(()) => GrantOutcome::Verified(grant),
            Err(reason) => GrantOutcome::Rejected(reason),
        },
        Err(_) => GrantOutcome::Rejected(GRANT_MALFORMED),
    }
}

/// HMAC-SHA256 of `message` under `key` (RFC 2104 with SHA-256).
pub(super) fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; MAC_BYTES] {
    let mut block = [0u8; HMAC_BLOCK_BYTES];
    if key.len() > HMAC_BLOCK_BYTES {
        block[..MAC_BYTES].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [HMAC_INNER_PAD; HMAC_BLOCK_BYTES];
    let mut outer_pad = [HMAC_OUTER_PAD; HMAC_BLOCK_BYTES];
    for (index, byte) in block.iter().enumerate() {
        inner_pad[index] ^= byte;
        outer_pad[index] ^= byte;
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(message);
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner);
    let mut mac = [0u8; MAC_BYTES];
    mac.copy_from_slice(&outer.finalize());
    mac
}

/// Compares two byte strings without an early exit.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |carry, (a, b)| carry | (a ^ b))
        == 0
}

/// Trims ASCII whitespace from both ends of a key file's bytes.
fn trim_ascii(raw: &[u8]) -> Vec<u8> {
    let start = raw
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(raw.len());
    let end = raw
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(start, |index| index + 1);
    raw[start..end].to_vec()
}

#[cfg(test)]
#[path = "token_tests.rs"]
mod tests;
