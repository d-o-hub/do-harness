//! A thread's replies are read to the end: the ledger and the conversation
//! digest bound into the readiness receipt must see every reply (#732).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

#[cfg(unix)]
use support::pr_readiness::{fake_gh_router, run_pr};

/// Fixture helpers for the paged reply cases.
#[cfg(unix)]
mod replies {
    use serde_json::{Value, json};

    use crate::support::pr_readiness::{fake_gh_router, run_pr};

    /// One comment; the caller decides the body of the interesting one.
    pub(super) fn comment(i: usize, body: &str) -> Value {
        json!({
            "id": format!("c{i}"),
            "author": { "login": "rev" },
            "body": body,
            "createdAt": "2026-12-01T00:00:00Z",
            "url": format!("https://example.invalid/comment/{i}")
        })
    }

    /// A contiguous run of comments; the last one carries `last_body`.
    pub(super) fn comments(ids: std::ops::RangeInclusive<usize>, last_body: &str) -> Vec<Value> {
        let last = *ids.end();
        ids.map(|i| {
            if i == last {
                comment(i, last_body)
            } else {
                comment(i, &format!("reply {i}"))
            }
        })
        .collect()
    }

    /// The outer review-thread page: one thread, its first reply page, and the
    /// nested page info that says whether more replies exist.
    pub(super) fn thread_page(nodes: &[Value], has_next: bool, cursor: Option<&str>) -> Value {
        json!({
            "data": { "repository": { "pullRequest": { "reviewThreads": {
                // One thread page; only the nested reply list pages here.
                "pageInfo": { "hasNextPage": false, "endCursor": null },
                "nodes": [{
                    "id": "thread_101",
                    // Resolved so the fixture is ready; the replies still enter
                    // the ledger and therefore the digest.
                    "isResolved": true,
                    "isOutdated": false,
                    "path": "src/late.rs",
                    "line": 10,
                    "comments": {
                        "pageInfo": { "hasNextPage": has_next, "endCursor": cursor },
                        "nodes": nodes
                    }
                }]
            } } } }
        })
    }

    /// Runs `pr ready` against the fixture; `second` is the reply page the
    /// thread list omits, so `None` builds the single-page control.
    pub(super) fn run(second: Option<Vec<Value>>, last_body: &str) -> Value {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let bin = fake_gh_router(root);
        std::fs::write(
            root.join("view.json"),
            r#"{"number": 3101, "baseRefName": "main", "headRefOid": "headreplies", "mergeStateStatus": "CLEAN", "mergeable": "MERGEABLE"}"#,
        )
        .unwrap();
        std::fs::write(root.join("comments.json"), "[]").unwrap();
        // `second` is the page the thread list omits; only the one-page run
        // carries every reply in the list itself.
        let all = second.is_none();
        std::fs::write(
            root.join("graphql.json"),
            serde_json::to_string(&thread_page(
                &if all {
                    comments(1..=101, last_body)
                } else {
                    comments(1..=100, "reply 100")
                },
                !all,
                (!all).then_some("reply_p2"),
            ))
            .unwrap(),
        )
        .unwrap();
        if let Some(rest) = second {
            std::fs::write(
                root.join("replies_thread_101_reply_p2.json"),
                serde_json::to_string(&serde_json::json!({
                    "data": { "node": { "comments": {
                        "pageInfo": { "hasNextPage": false, "endCursor": "reply_end" },
                        "nodes": rest
                    } } }
                }))
                .unwrap(),
            )
            .unwrap();
        }
        let (code, stdout, stderr) =
            run_pr(root, &bin, &["pr", "ready", "3101", "--format", "json"]);
        assert_eq!(code, Some(0), "fixture must be ready:\n{stderr}");
        if !all {
            assert!(
                root.join("thread_requests.txt").exists(),
                "a thread past its first page must be read again by id:\n{stderr}"
            );
        }
        serde_json::from_str(&stdout).expect("json report")
    }
}

/// A thread whose replies span two pages must land in the ledger completely:
/// the digest of the two-page read equals the digest of the same 101 comments
/// delivered in one page, and editing only the last reply moves it.
///
/// Before this, the outer query asked for `comments(first: 100)` with no nested
/// page info, so the 101st reply was invisible to both the ledger and the
/// digest bound into the readiness receipt (#732).
#[cfg(unix)]
#[test]
fn reply_pages_complete_the_ledger_and_the_digest() {
    let paged = replies::run(
        Some(replies::comments(101..=101, "last reply")),
        "last reply",
    );
    let one_page = replies::run(None, "last reply");
    assert_eq!(
        paged["conversations"]["conversation_inventory_digest"],
        one_page["conversations"]["conversation_inventory_digest"],
        "two reply pages must produce the same digest as one page with the same comments"
    );

    let edited = replies::run(
        Some(replies::comments(101..=101, "last reply edited")),
        "last reply edited",
    );
    assert_ne!(
        paged["conversations"]["conversation_inventory_digest"],
        edited["conversations"]["conversation_inventory_digest"],
        "editing the 101st reply alone must change the digest"
    );
}

/// A thread that fits in one page must not trigger a follow-up request.
#[cfg(unix)]
#[test]
fn a_one_page_thread_needs_no_reply_request() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);
    std::fs::write(
        root.join("view.json"),
        r#"{"number": 3102, "baseRefName": "main", "headRefOid": "headonepage", "mergeStateStatus": "CLEAN", "mergeable": "MERGEABLE"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("graphql.json"),
        serde_json::to_string(&serde_json::json!({
            "data": { "repository": { "pullRequest": { "reviewThreads": {
                "pageInfo": { "hasNextPage": false, "endCursor": null },
                "nodes": [{
                    "id": "thread_small",
                    "isResolved": true,
                    "isOutdated": false,
                    "comments": {
                        "pageInfo": { "hasNextPage": false, "endCursor": null },
                        "nodes": [
                            { "id": "c1", "author": { "login": "rev" }, "body": "root" },
                            { "id": "c2", "author": { "login": "rev" }, "body": "reply" }
                        ]
                    }
                }]
            } } } }
        }))
        .unwrap(),
    )
    .unwrap();

    let (code, _stdout, stderr) = run_pr(root, &bin, &["pr", "ready", "3102", "--format", "json"]);
    assert_eq!(code, Some(0), "fixture must be ready:\n{stderr}");
    assert!(
        !root.join("thread_requests.txt").exists(),
        "a complete single page must not ask for replies again"
    );
}

/// A reply page that claims another page but keeps its cursor is an error, not
/// a quietly truncated ledger.
#[cfg(unix)]
#[test]
fn a_stalled_reply_cursor_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);
    std::fs::write(
        root.join("view.json"),
        r#"{"number": 3103, "baseRefName": "main", "headRefOid": "headstall", "mergeStateStatus": "CLEAN", "mergeable": "MERGEABLE"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("graphql.json"),
        serde_json::to_string(&serde_json::json!({
            "data": { "repository": { "pullRequest": { "reviewThreads": {
                "pageInfo": { "hasNextPage": false, "endCursor": null },
                "nodes": [{
                    "id": "thread_stall",
                    "isResolved": true,
                    "isOutdated": false,
                    "comments": {
                        "pageInfo": { "hasNextPage": true, "endCursor": "reply_p2" },
                        "nodes": [{ "id": "c1", "author": { "login": "rev" }, "body": "root" }]
                    }
                }]
            } } } }
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(
        root.join("replies_thread_stall_reply_p2.json"),
        serde_json::to_string(&serde_json::json!({
            "data": { "node": { "comments": {
                "pageInfo": { "hasNextPage": true, "endCursor": "reply_p2" },
                "nodes": [{ "id": "c2", "author": { "login": "rev" }, "body": "reply" }]
            } } }
        }))
        .unwrap(),
    )
    .unwrap();

    let (code, stdout, stderr) = run_pr(root, &bin, &["pr", "ready", "3103", "--format", "json"]);
    assert_ne!(code, Some(0), "a stalled reply cursor must fail:\n{stdout}");
    assert!(
        stderr.contains("did not advance"),
        "the failure must name the stalled cursor:\n{stderr}"
    );
    assert!(
        !stdout.contains("\"ready\": true"),
        "no readiness may be reported from a partial inventory:\n{stdout}"
    );
}

/// A failed reply page fails the read: the ledger cannot be completed from the
/// first page alone.
#[cfg(unix)]
#[test]
fn a_failed_reply_page_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);
    std::fs::write(
        root.join("view.json"),
        r#"{"number": 3104, "baseRefName": "main", "headRefOid": "headfail", "mergeStateStatus": "CLEAN", "mergeable": "MERGEABLE"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("graphql.json"),
        serde_json::to_string(&serde_json::json!({
            "data": { "repository": { "pullRequest": { "reviewThreads": {
                "pageInfo": { "hasNextPage": false, "endCursor": null },
                "nodes": [{
                    "id": "thread_fail",
                    "isResolved": true,
                    "isOutdated": false,
                    "comments": {
                        "pageInfo": { "hasNextPage": true, "endCursor": "reply_p2" },
                        "nodes": [{ "id": "c1", "author": { "login": "rev" }, "body": "root" }]
                    }
                }]
            } } } }
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(root.join("fail_replies_thread_fail"), "1").unwrap();

    let (code, stdout, stderr) = run_pr(root, &bin, &["pr", "ready", "3104", "--format", "json"]);
    assert_ne!(code, Some(0), "a failed reply page must fail:\n{stdout}");
    assert!(
        stderr.contains("reviewThreadComments"),
        "the failure must name the reply read:\n{stderr}"
    );
    assert!(
        !stdout.contains("\"ready\": true"),
        "no readiness may be reported from a partial inventory:\n{stdout}"
    );
}
