//! Grant context tests over the flat route: the principal a protection
//! accepts and the request id the gateway asserts.
//!
//! A valid signature is not enough on its own: the grant must also have been
//! issued to a principal this deployment trusts, and it must belong to the
//! request it arrived with.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[tokio::test(flavor = "current_thread")]
async fn a_grant_for_an_unaccepted_principal_is_denied() {
    let fixture = fixture_with_audit(false).await;
    let foreign = Grant {
        principal: "intern-bot".to_string(),
        ..grant()
    };
    let reason = denial_reason(
        post_tool_call(
            &fixture.router,
            merge_body("acme/widget", 123, HEAD),
            &[(GRANT_HEADER, token(&foreign).as_str())],
        )
        .await,
    )
    .await;
    assert_eq!(reason, GRANT_PRINCIPAL_REJECTED);
    assert_eq!(fixture.upstream.call_count(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn a_grant_paired_with_another_request_id_is_denied() {
    let fixture = fixture_with_audit(false).await;
    let signed = token(&grant());
    let body = merge_body("acme/widget", 123, HEAD);

    // The gateway's asserted id disagrees with the grant: a conflict.
    let reason = denial_reason(
        post_tool_call(
            &fixture.router,
            body.clone(),
            &[
                (GRANT_HEADER, signed.as_str()),
                (REQUEST_ID_HEADER, "req-2"),
            ],
        )
        .await,
    )
    .await;
    assert_eq!(reason, GRANT_CONFLICTING);
    assert_eq!(fixture.upstream.call_count(), 0);

    // Two distinct asserted ids are the same conflict, never a choice between
    // them.
    let reason = denial_reason(
        post_tool_call(
            &fixture.router,
            body.clone(),
            &[
                (GRANT_HEADER, signed.as_str()),
                (REQUEST_ID_HEADER, "req-1"),
                (REQUEST_ID_HEADER, "req-2"),
            ],
        )
        .await,
    )
    .await;
    assert_eq!(reason, GRANT_CONFLICTING);
    assert_eq!(fixture.upstream.call_count(), 0);

    // An agreeing id forwards exactly once.
    let response = post_tool_call(
        &fixture.router,
        body,
        &[
            (GRANT_HEADER, signed.as_str()),
            (REQUEST_ID_HEADER, "req-1"),
        ],
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(fixture.upstream.call_count(), 1);
    assert_eq!(fixture.upstream.merged.lock().len(), 1);
}
