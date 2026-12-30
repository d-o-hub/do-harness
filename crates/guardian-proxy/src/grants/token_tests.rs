//! Unit tests for grant tokens (`grants/token.rs`).
//!
//! The signature is the only thing that makes a grant trustworthy, so these
//! cases pin the MAC against a published vector, every shape that is not a
//! token, and the expiry boundary.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{Grant, GrantOutcome, hmac_sha256, verify_token};
use crate::grants::{GRANT_EXPIRED, GRANT_MALFORMED, GRANT_UNVERIFIED};

/// The clock every case pins.
const NOW: i64 = 1_700_000_000;

/// A key of the minimum accepted length.
fn key() -> Vec<u8> {
    b"0123456789abcdef0123456789abcdef".to_vec()
}

fn grant() -> Grant {
    Grant {
        principal: "ci-bot".to_string(),
        request_id: "req-1".to_string(),
        action: "merge".to_string(),
        repository: "acme/widget".to_string(),
        resource: "123".to_string(),
        revision: Some("a1b2c3".to_string()),
        expires_at: NOW + 60,
    }
}

#[test]
fn hmac_sha256_matches_rfc_4231_case_one() {
    let key = [0x0b_u8; 20];
    let mac = hmac_sha256(&key, b"Hi There");
    assert_eq!(
        hex::encode(mac),
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
}

#[test]
fn signed_grant_round_trips() {
    let token = grant().sign(&key()).expect("sign");
    let resolved = verify_token(&token, &key(), NOW);
    assert_eq!(resolved, GrantOutcome::Verified(grant()));
}

#[test]
fn every_token_shape_that_is_not_a_grant_is_malformed() {
    for token in [
        "",
        "v1",
        "v1.abc",
        "v1.abc.def.ghi",
        "v2.00.00",
        "v1.zz.00",
        "v1.00.zz",
    ] {
        assert_eq!(
            verify_token(token, &key(), NOW),
            GrantOutcome::Rejected(GRANT_MALFORMED),
            "{token}"
        );
    }
}

#[test]
fn a_tampered_payload_or_foreign_key_fails_closed() {
    let grant = grant();
    let token = grant.sign(&key()).expect("sign");
    let mut parts: Vec<String> = token.split('.').map(str::to_string).collect();
    let widened = hex::encode(
        serde_json::to_vec(&Grant {
            resource: "999".to_string(),
            ..grant.clone()
        })
        .expect("serialize"),
    );
    parts[1] = widened;
    let tampered = parts.join(".");
    assert_eq!(
        verify_token(&tampered, &key(), NOW),
        GrantOutcome::Rejected(GRANT_UNVERIFIED)
    );
    assert_eq!(
        verify_token(&token, b"ffffffffffffffffffffffffffffffff", NOW),
        GrantOutcome::Rejected(GRANT_UNVERIFIED)
    );
    // A well-formed MAC of the wrong length is a failed signature, not a
    // malformed token: the payload never reaches the parser.
    assert_eq!(
        verify_token("v1.7b7d.00", &key(), NOW),
        GrantOutcome::Rejected(GRANT_UNVERIFIED)
    );
}

#[test]
fn a_grant_expires_exactly_at_its_expiry() {
    let grant = grant();
    assert_eq!(grant.check(grant.expires_at - 1), Ok(()));
    assert_eq!(grant.check(grant.expires_at), Err(GRANT_EXPIRED));
    assert_eq!(grant.check(grant.expires_at + 1), Err(GRANT_EXPIRED));
    let token = grant.sign(&key()).expect("sign");
    assert_eq!(
        verify_token(&token, &key(), grant.expires_at),
        GrantOutcome::Rejected(GRANT_EXPIRED)
    );
}

#[test]
fn a_grant_with_an_empty_field_is_malformed() {
    for empty in [
        Grant {
            principal: " ".to_string(),
            ..grant()
        },
        Grant {
            request_id: String::new(),
            ..grant()
        },
        Grant {
            action: String::new(),
            ..grant()
        },
        Grant {
            repository: String::new(),
            ..grant()
        },
        Grant {
            resource: String::new(),
            ..grant()
        },
        Grant {
            revision: Some(String::new()),
            ..grant()
        },
    ] {
        assert_eq!(empty.check(NOW), Err(GRANT_MALFORMED));
    }
}
