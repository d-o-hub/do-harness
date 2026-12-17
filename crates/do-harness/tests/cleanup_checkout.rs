//! Coverage for the default `cleanup` pass: the checkout it removes is named in
//! the report, and a checkout holding ignored files is refused instead of being
//! deleted behind a clean-looking status.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use support::cleanup::{Fixture, candidate, git, merged_pr};

#[test]
fn a_checkout_with_ignored_files_is_refused_instead_of_deleted() {
    let fixture = Fixture::new();
    let worktree = fixture.worktree("ignored");
    let head = fixture.head("ignored");
    fixture.merge("ignored");
    fixture.prs("[]", &merged_pr(801, &head));
    std::fs::write(worktree.join(".env"), "SECRET=keep-me\n").unwrap();
    assert_eq!(
        git(&worktree, &["status", "--porcelain"]),
        "",
        "an ignored file leaves the status clean, which is why the guard needs its own probe"
    );

    let (code, document, stderr) = fixture.json(&["cleanup", "--format", "json"]);
    assert_eq!(code, Some(0), "a safety refusal is not an error: {stderr}");
    let candidate = candidate(&document, &worktree);
    assert_eq!(candidate["verdict"], "refused", "{document}");
    assert_eq!(candidate["reason"], "ignored_files", "{document}");
    assert_eq!(
        std::fs::read_to_string(worktree.join(".env")).unwrap(),
        "SECRET=keep-me\n",
        "the ignored file must survive a pass that reports it would delete it"
    );
}

#[test]
fn the_default_pass_discloses_the_checkout_it_removes() {
    let fixture = Fixture::new();
    let worktree = fixture.worktree("disclosed");
    let head = fixture.head("disclosed");
    fixture.merge("disclosed");
    fixture.prs("[]", &merged_pr(802, &head));

    let (code, text, stderr) = fixture.run(&["cleanup", "--dry-run"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        text.contains("checkout would be removed"),
        "a dry run must name the checkout, not only the build tree: {text}"
    );
    assert!(worktree.is_dir(), "a dry run removes nothing");

    let (code, dry, stderr) = fixture.json(&["cleanup", "--dry-run", "--format", "json"]);
    assert_eq!(code, Some(0), "{stderr}\n{dry}");
    let candidate_value = candidate(&dry, &worktree);
    assert_eq!(candidate_value["verdict"], "eligible", "{dry}");
    let checkout_bytes = candidate_value["checkout_bytes"]
        .as_u64()
        .expect("the checkout's own size is part of the report");

    let (code, applied, stderr) = fixture.json(&["cleanup", "--format", "json"]);
    assert_eq!(code, Some(0), "{stderr}\n{applied}");
    let applied = candidate(&applied, &worktree);
    assert_eq!(applied["verdict"], "cleaned", "{applied}");
    assert!(!worktree.exists(), "the checkout is removed");
    let reclaimed = applied["reclaimed_bytes"].as_u64().unwrap();
    let target = applied["target_bytes"].as_u64().unwrap();
    assert!(
        reclaimed >= target.saturating_add(checkout_bytes),
        "reclaimed {reclaimed} must cover the build tree {target} and the checkout {checkout_bytes}"
    );
}
