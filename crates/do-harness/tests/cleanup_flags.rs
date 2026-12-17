//! The build-only `do-harness cleanup` filters belong to one pass.
//!
//! Either checkout pass must refuse them before it reads the registry or
//! removes anything: `--worktree` reads as a restriction, so dropping it would
//! widen a one-checkout request to every eligible checkout.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

mod support;

use support::cleanup::{Fixture, git, merged_pr};

#[test]
fn checkout_passes_reject_the_build_cleanup_flags_before_touching_anything() {
    let fixture = Fixture::new();
    let first = fixture.worktree("first");
    let second = fixture.worktree("second");
    fixture.prs("[]", "[]");
    let heads = [
        git(&first, &["rev-parse", "HEAD"]).trim().to_owned(),
        git(&second, &["rev-parse", "HEAD"]).trim().to_owned(),
    ];
    let registry = git(&fixture.root, &["worktree", "list"]);
    let rescue = fixture.dir.path().join("rescue");
    let first_arg = first.to_str().unwrap();
    let target_arg = first.join("target");
    let target_arg = target_arg.to_str().unwrap();
    let rescue_arg = rescue.to_str().unwrap();

    let cases: [(&str, &[&str], &str); 15] = [
        ("--worktrees", &["--worktree", first_arg], "--worktree"),
        (
            "--worktrees",
            &["--worktree", first_arg, "--apply"],
            "--worktree",
        ),
        ("--worktrees", &["--keep", "0"], "--keep"),
        ("--worktrees", &["--keep", "2"], "--keep"),
        ("--worktrees", &["--target-dir", target_arg], "--target-dir"),
        ("--worktrees", &["--include-shared"], "--include-shared"),
        ("--worktrees", &["--optimistic"], "--optimistic"),
        ("--orphans", &["--worktree", first_arg], "--worktree"),
        (
            "--orphans",
            &["--worktree", first_arg, "--apply"],
            "--worktree",
        ),
        ("--orphans", &["--keep", "0"], "--keep"),
        ("--orphans", &["--keep", "2"], "--keep"),
        ("--orphans", &["--target-dir", target_arg], "--target-dir"),
        ("--orphans", &["--include-shared"], "--include-shared"),
        ("--orphans", &["--optimistic"], "--optimistic"),
        (
            "--orphans",
            &["--rescue", rescue_arg, "--optimistic"],
            "--optimistic",
        ),
    ];

    for (pass, flags, flag) in cases {
        let mut args = vec!["cleanup", pass];
        args.extend_from_slice(flags);
        let (code, _stdout, stderr) = fixture.run(&args);
        assert_eq!(code, Some(2), "{}: {stderr}", args.join(" "));
        assert!(stderr.contains(pass), "{}: {stderr}", args.join(" "));
        assert!(stderr.contains(flag), "{}: {stderr}", args.join(" "));
        assert!(
            stderr.contains("only implemented for build cleanup"),
            "{}: {stderr}",
            args.join(" ")
        );
    }

    assert!(first.is_dir(), "a rejected invocation removes no checkout");
    assert!(second.is_dir(), "a rejected invocation removes no checkout");
    assert!(first.join("target").is_dir(), "no build tree is touched");
    assert_eq!(
        git(&first, &["rev-parse", "HEAD"]).trim(),
        heads[0],
        "the first HEAD must not move"
    );
    assert_eq!(
        git(&second, &["rev-parse", "HEAD"]).trim(),
        heads[1],
        "the second HEAD must not move"
    );
    assert_eq!(
        git(&fixture.root, &["worktree", "list"]),
        registry,
        "a rejected invocation never prunes the registry"
    );
    assert!(
        !rescue.exists(),
        "a rejected invocation writes no rescue pack"
    );
}

#[test]
fn build_filters_and_checkout_previews_still_report_their_candidates() {
    let fixture = Fixture::new();
    let landed = fixture.worktree("landed");
    let head = fixture.head("landed");
    fixture.merge("landed");
    fixture.prs("[]", &merged_pr(7, &head));

    let (code, document, stderr) = fixture.json(&["cleanup", "--keep", "0", "--format", "json"]);
    assert_eq!(code, Some(0), "{stderr}\n{document}");
    assert!(landed.join("target").is_dir(), "the default is a dry run");

    let (code, document, stderr) = fixture.json(&["cleanup", "--worktrees", "--format", "json"]);
    assert_eq!(code, Some(0), "{stderr}\n{document}");
    assert_eq!(document["schema_version"], 1, "{document}");
    assert_eq!(document["pass"], "worktrees", "{document}");
    assert_eq!(document["dry_run"], true, "{document}");
    let verdicts = document["verdicts"]
        .as_array()
        .unwrap_or_else(|| panic!("a checkout preview carries a verdicts array: {document}"));
    let verdict = verdicts
        .iter()
        .find(|verdict| {
            verdict["worktree"]
                .as_str()
                .is_some_and(|path| Path::new(path) == landed)
        })
        .unwrap_or_else(|| panic!("the linked worktree must be reported: {document}"));
    assert_eq!(verdict["action"], "remove", "{document}");
    assert!(landed.is_dir(), "a checkout preview reclaims nothing");

    let (code, document, stderr) = fixture.json(&["cleanup", "--orphans", "--format", "json"]);
    assert_eq!(code, Some(0), "{stderr}\n{document}");
    assert_eq!(document["pass"], "orphans", "{document}");
    assert_eq!(document["dry_run"], true, "{document}");
    assert!(document["verdicts"].is_array(), "{document}");
}
