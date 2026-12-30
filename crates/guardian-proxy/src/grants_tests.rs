//! Unit tests for request-scoped grants (`grants.rs`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::token::hmac_sha256;
use super::*;
use serde_json::json;

/// A key of the minimum accepted length.
fn key() -> Vec<u8> {
    b"0123456789abcdef0123456789abcdef".to_vec()
}

/// The clock every case pins.
const NOW: i64 = 1_700_000_000;

fn merge_call() -> McpLikeToolCall {
    McpLikeToolCall::new(
        "repo.merge_pull_request",
        Some(json!({"repository": "acme/widget", "number": 123, "sha": "a1b2c3"})),
    )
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

fn protection(yaml: &str) -> ProtectedTool {
    serde_yaml::from_str(yaml).expect("parse protection")
}

fn merge_protection() -> ProtectedTool {
    protection(
        r"
tool: repo.merge_pull_request
action: merge
repository: repository
resource: number
revision: sha
revision_enforcement: upstream
",
    )
}

fn denied_reason(decision: PolicyDecision) -> String {
    match decision {
        PolicyDecision::Deny { reason } => reason,
        other => panic!("expected a denial, got {other:?}"),
    }
}

/// RFC 4231 test case 1: HMAC-SHA256 over SHA-256 must match the published
/// vector, which is what proves the hand-rolled MAC is HMAC at all.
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

#[test]
fn resolve_distinguishes_absent_conflicting_and_verified_grants() {
    let policy = GrantPolicy::new(&key(), vec![merge_protection()]).expect("policy");
    assert_eq!(policy.resolve(&[], NOW), GrantOutcome::NotSupplied);
    assert_eq!(policy.resolve(&["", "  "], NOW), GrantOutcome::NotSupplied);
    let token = grant().sign(&key()).expect("sign");
    assert_eq!(
        policy.resolve(&[token.as_str()], NOW),
        GrantOutcome::Verified(grant())
    );
    assert_eq!(
        policy.resolve(&[token.as_str(), "v1.00.00"], NOW),
        GrantOutcome::Rejected(GRANT_CONFLICTING)
    );
    assert_eq!(
        policy.resolve(&[token.as_str(), token.as_str()], NOW),
        GrantOutcome::Verified(grant())
    );
}

#[test]
fn a_key_shorter_than_the_floor_or_a_bad_mapping_is_rejected() {
    let short = GrantPolicy::new(b"short", vec![merge_protection()]).expect_err("short key");
    assert!(short.to_string().contains("at least"), "{short}");
    let bad = GrantPolicy::new(
        &key(),
        vec![protection("tool: t\nrepository: ''\nresource: r\n")],
    )
    .expect_err("empty mapping");
    assert!(bad.to_string().contains("repository"), "{bad}");
}

#[test]
fn mapping_validation_names_the_first_defect() {
    let cases = [
        ("tool: ''\nrepository: a\nresource: b\n", "pattern"),
        (
            "tool: t\naction: ' '\nrepository: a\nresource: b\n",
            "empty action",
        ),
        ("tool: t\nrepository: ''\nresource: b\n", "repository"),
        ("tool: t\nrepository: a\nresource: ''\n", "resource"),
        (
            "tool: t\nrepository: a\nresource: b\nrevision: ''\nrevision_enforcement: upstream\n",
            "revision",
        ),
        (
            "tool: t\nrepository: a\nresource: b\nrevision: a..b\nrevision_enforcement: upstream\n",
            "dotted argument path",
        ),
        (
            "tool: t\nrepository: a.*\nresource: b\n",
            "without wildcards",
        ),
        (
            "tool: t\nrepository: a\nresource: b\nrevision: sha\n",
            "no revision_enforcement",
        ),
        (
            "tool: t\nrepository: a\nresource: b\nrevision: sha\nrevision_enforcement: preflight\n",
            "leaves the race open",
        ),
        (
            "tool: t\nrepository: a\nresource: b\nrevision_enforcement: upstream\n",
            "without a revision mapping",
        ),
    ];
    for (yaml, want) in cases {
        let error = protection(yaml).validate().expect_err(yaml);
        assert!(error.contains(want), "{yaml}: {error}");
    }
    assert_eq!(
        validate_protection(&[merge_protection(), merge_protection()]).unwrap_err(),
        "protected tool 'repo.merge_pull_request' is declared twice; one mapping per tool pattern"
    );
}

#[test]
fn the_action_defaults_to_the_tool_name() {
    let protection = protection("tool: repo.merge\nrepository: repository\nresource: number\n");
    assert_eq!(protection.action_name(), "repo.merge");
    assert!(protection.covers("repo.merge"));
    assert!(!protection.covers("repo.close"));
    assert_eq!(
        protection.authorize(&merge_call(), &RequestScope::without_grant(&merge_call())),
        PolicyDecision::Deny {
            reason: GRANT_MISSING.to_string(),
        }
    );
}

#[test]
fn a_matching_grant_authorizes_the_call() {
    let call = merge_call();
    let scope = RequestScope::from_grant(&call, grant(), NOW);
    assert_eq!(
        merge_protection().authorize(&call, &scope),
        PolicyDecision::Allow
    );
    assert_eq!(scope.principal(), Some("ci-bot"));
}

#[test]
fn every_changed_scope_field_denies_with_a_stable_reason() {
    let call = merge_call();
    let protected = merge_protection();
    let cases = [
        (
            Grant {
                principal: "other-bot".to_string(),
                ..grant()
            },
            None,
        ),
        (
            Grant {
                request_id: "req-2".to_string(),
                ..grant()
            },
            None,
        ),
        (
            Grant {
                action: "close".to_string(),
                ..grant()
            },
            Some(GRANT_SCOPE_ACTION),
        ),
        (
            Grant {
                repository: "acme/other".to_string(),
                ..grant()
            },
            Some(GRANT_SCOPE_REPOSITORY),
        ),
        (
            Grant {
                resource: "124".to_string(),
                ..grant()
            },
            Some(GRANT_SCOPE_RESOURCE),
        ),
        (
            Grant {
                revision: Some("deadbeef".to_string()),
                ..grant()
            },
            Some(GRANT_SCOPE_REVISION),
        ),
        (
            Grant {
                revision: None,
                ..grant()
            },
            Some(GRANT_SCOPE_REVISION),
        ),
    ];
    for (issued, want) in cases {
        let scope = RequestScope::from_grant(&call, issued.clone(), NOW);
        match want {
            // A different principal or request id is a different request, not a
            // different scope: the grant still covers this call, and the audit
            // correlation id is what separates the two.
            None => assert_eq!(protected.authorize(&call, &scope), PolicyDecision::Allow),
            Some(want) => {
                let before = scope.correlation_id().to_string();
                assert_eq!(denied_reason(protected.authorize(&call, &scope)), want);
                let distinct = RequestScope::from_grant(&call, grant(), NOW);
                assert_ne!(before, distinct.correlation_id());
            }
        }
    }
}

#[test]
fn a_call_without_the_mapped_argument_denies() {
    let protected = merge_protection();
    let cases = [
        (
            McpLikeToolCall::new(
                "repo.merge_pull_request",
                Some(json!({"number": 123, "sha": "a1b2c3"})),
            ),
            GRANT_ARGUMENT_REPOSITORY,
        ),
        (
            McpLikeToolCall::new(
                "repo.merge_pull_request",
                Some(json!({"repository": "acme/widget", "sha": "a1b2c3"})),
            ),
            GRANT_ARGUMENT_RESOURCE,
        ),
        (
            McpLikeToolCall::new(
                "repo.merge_pull_request",
                Some(json!({"repository": "acme/widget", "number": 123})),
            ),
            GRANT_ARGUMENT_REVISION,
        ),
        (
            McpLikeToolCall::new("repo.merge_pull_request", None),
            GRANT_ARGUMENT_REPOSITORY,
        ),
    ];
    for (call, want) in cases {
        // The scope is built from the canonical call so the grant itself is
        // usable; only the argument mapping differs.
        let scope = RequestScope::from_grant(&call, grant(), NOW);
        assert_eq!(denied_reason(protected.authorize(&call, &scope)), want);
    }
}

#[test]
fn a_number_argument_binds_to_the_textual_resource() {
    let call = McpLikeToolCall::new(
        "repo.merge_pull_request",
        Some(json!({"repository": "acme/widget", "number": 123, "sha": "a1b2c3"})),
    );
    let scope = RequestScope::from_grant(&call, grant(), NOW);
    assert_eq!(
        merge_protection().authorize(&call, &scope),
        PolicyDecision::Allow
    );
    assert_eq!(argument_value(&call, "number").as_deref(), Some("123"));
    assert_eq!(argument_value(&call, "missing"), None);
    assert_eq!(argument_value(&call, "number.deeper"), None);
}

#[test]
fn a_rejected_grant_reason_reaches_the_decision() {
    let call = merge_call();
    let scope = RequestScope::rejected(&call, GRANT_EXPIRED);
    assert_eq!(
        denied_reason(merge_protection().authorize(&call, &scope)),
        GRANT_EXPIRED
    );
    assert_eq!(scope.principal(), None);
}

#[test]
fn the_correlation_id_is_opaque_stable_and_scope_dependent() {
    let call = merge_call();
    let scoped = RequestScope::from_grant(&call, grant(), NOW);
    let again = RequestScope::from_grant(&call, grant(), NOW);
    assert_eq!(scoped.correlation_id(), again.correlation_id());
    assert_eq!(scoped.correlation_id().len(), CORRELATION_ID_CHARS);
    assert!(
        scoped
            .correlation_id()
            .chars()
            .all(|c| c.is_ascii_hexdigit())
    );
    for secret in ["ci-bot", "req-1", "acme/widget", "a1b2c3"] {
        assert!(!scoped.correlation_id().contains(secret), "{secret}");
    }
    let unscoped = RequestScope::without_grant(&call);
    assert_ne!(scoped.correlation_id(), unscoped.correlation_id());
    let other = RequestScope::from_grant(
        &call,
        Grant {
            request_id: "req-2".to_string(),
            ..grant()
        },
        NOW,
    );
    assert_ne!(scoped.correlation_id(), other.correlation_id());
}

#[test]
fn a_key_file_is_trimmed_and_read() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("grant.key");
    std::fs::write(
        &path,
        format!("{}\n", String::from_utf8(key()).expect("utf8")),
    )
    .expect("write key");
    let policy = GrantPolicy::load(&path, vec![merge_protection()]).expect("load");
    let token = grant().sign(&key()).expect("sign");
    assert_eq!(
        policy.resolve(&[token.as_str()], NOW),
        GrantOutcome::Verified(grant())
    );
    assert_eq!(policy.protected().len(), 1);

    let empty = dir.path().join("empty.key");
    std::fs::write(&empty, "\n").expect("write");
    let error = GrantPolicy::load(&empty, vec![merge_protection()]).expect_err("empty key");
    assert!(error.to_string().contains("at least"), "{error}");
    let error =
        GrantPolicy::load(&dir.path().join("absent.key"), vec![]).expect_err("missing key file");
    assert!(error.to_string().contains("grant_key_file"), "{error}");
}
