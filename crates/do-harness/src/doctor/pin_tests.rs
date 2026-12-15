//! The tracked-pin check: parsing, tag selection, and the verdicts.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

use super::{PIN_FILE, PinVerdict, check, pin_version, tags, upstream_repo, version_token};

/// A repository holding `versions` as tags, plus one non-version tag.
fn tagged_repo(dir: &Path, versions: &[&str]) {
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git runs");
        assert!(status.status.success(), "{args:?}: {status:?}");
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "release"]);
    for version in versions {
        git(&["tag", version]);
    }
    git(&["tag", "sensor-pack-1"]);
}

fn write_pin(dir: &Path, text: &str) {
    let path = dir.join(PIN_FILE);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("pin dir");
    std::fs::write(path, text).expect("pin file");
}

#[test]
fn a_pin_key_wins_over_a_bare_version() {
    let text = "pin = 0.10.0\nvalidated_through = 0.9.0\n";
    assert_eq!(pin_version(text).as_deref(), Some("0.10.0"));
}

#[test]
fn a_pin_file_without_a_key_still_yields_its_version() {
    assert_eq!(pin_version("tracked: v0.8.1\n").as_deref(), Some("0.8.1"));
    assert_eq!(pin_version("\n\n"), None);
}

#[test]
fn version_tokens_lose_their_decoration() {
    assert_eq!(version_token("v0.12.0").as_deref(), Some("0.12.0"));
    assert_eq!(version_token("\"0.12.0\"").as_deref(), Some("0.12.0"));
    assert_eq!(version_token("0.12.0-rc.1").as_deref(), Some("0.12.0"));
    assert_eq!(version_token("sensor-pack-1"), None);
}

#[test]
fn only_version_tags_are_release_candidates() {
    let listing = "\
d1\trefs/tags/v0.9.0
d2\trefs/tags/v0.11.0
d3\trefs/tags/sensor-pack-1
d4\trefs/tags/v0.10.0
";
    assert_eq!(tags(listing), ["0.9.0", "0.11.0", "0.10.0"]);
    assert_eq!(tags(""), Vec::<String>::new());
}

#[tokio::test]
async fn a_pin_behind_the_newest_tag_is_reported_as_behind() {
    let upstream = tempfile::tempdir().expect("upstream dir");
    tagged_repo(upstream.path(), &["v0.10.0", "v0.11.0"]);
    let workspace = tempfile::tempdir().expect("workspace");
    write_pin(
        workspace.path(),
        "pin = 0.10.0\nvalidated_through = 0.9.0\n",
    );

    let verdict = check(
        workspace.path(),
        upstream.path().to_str().expect("utf-8 path"),
    )
    .await;
    assert_eq!(
        verdict,
        PinVerdict::Behind {
            pin: String::from("0.10.0"),
            newest: String::from("0.11.0"),
        }
    );
    let line = verdict.line();
    assert!(
        line.contains("[WARN] tracked pin 0.10.0 is behind"),
        "{line}"
    );
    assert!(line.contains("raise pin and validated_through"), "{line}");
    assert_eq!(verdict.to_json()["state"], "behind");
}

#[tokio::test]
async fn a_pin_on_the_newest_tag_is_reported_as_newest() {
    let upstream = tempfile::tempdir().expect("upstream dir");
    tagged_repo(upstream.path(), &["v0.10.0", "v0.11.0"]);
    let workspace = tempfile::tempdir().expect("workspace");
    write_pin(workspace.path(), "pin = 0.11.0\n");

    let verdict = check(
        workspace.path(),
        upstream.path().to_str().expect("utf-8 path"),
    )
    .await;
    assert_eq!(
        verdict,
        PinVerdict::Newest {
            pin: String::from("0.11.0")
        }
    );
    assert!(
        verdict
            .line()
            .contains("[OK] tracked pin 0.11.0 is the newest")
    );
}

#[tokio::test]
async fn a_pin_ahead_of_the_newest_tag_is_not_reported_as_behind() {
    let upstream = tempfile::tempdir().expect("upstream dir");
    tagged_repo(upstream.path(), &["v0.9.0"]);
    let workspace = tempfile::tempdir().expect("workspace");
    write_pin(workspace.path(), "pin = 0.11.0\n");

    let verdict = check(
        workspace.path(),
        upstream.path().to_str().expect("utf-8 path"),
    )
    .await;
    assert!(matches!(verdict, PinVerdict::Newest { .. }), "{verdict:?}");
}

#[tokio::test]
async fn a_workspace_without_a_pin_reports_absence_not_failure() {
    let upstream = tempfile::tempdir().expect("upstream dir");
    tagged_repo(upstream.path(), &["v0.11.0"]);
    let workspace = tempfile::tempdir().expect("workspace");

    let verdict = check(
        workspace.path(),
        upstream.path().to_str().expect("utf-8 path"),
    )
    .await;
    assert_eq!(verdict, PinVerdict::Absent);
    let line = verdict.line();
    assert!(line.starts_with("  [OK] tracked pin: absent"), "{line}");
    assert!(line.contains(PIN_FILE), "{line}");
}

#[tokio::test]
async fn a_pin_file_without_a_version_is_skipped_with_its_path() {
    let upstream = tempfile::tempdir().expect("upstream dir");
    tagged_repo(upstream.path(), &["v0.11.0"]);
    let workspace = tempfile::tempdir().expect("workspace");
    write_pin(workspace.path(), "no version here\n");

    let verdict = check(
        workspace.path(),
        upstream.path().to_str().expect("utf-8 path"),
    )
    .await;
    let PinVerdict::NoVersion { detail } = &verdict else {
        panic!("expected a versionless pin, got {verdict:?}");
    };
    assert!(detail.contains(PIN_FILE), "{detail}");
    assert!(
        verdict.line().starts_with("  [SKIP] tracked pin:"),
        "{verdict:?}"
    );
}

#[tokio::test]
async fn an_unreachable_upstream_skips_the_comparison_instead_of_failing() {
    let workspace = tempfile::tempdir().expect("workspace");
    write_pin(workspace.path(), "pin = 0.10.0\n");
    let missing = workspace.path().join("no-such-upstream");

    let verdict = check(workspace.path(), missing.to_str().expect("utf-8 path")).await;
    let PinVerdict::Unchecked { pin, reason } = &verdict else {
        panic!("expected an unchecked comparison, got {verdict:?}");
    };
    assert_eq!(pin, "0.10.0");
    assert_ne!(reason, "", "the skip names why it did not ask");
    let line = verdict.line();
    assert!(line.contains("[SKIP] tracked pin 0.10.0"), "{line}");
    assert!(line.contains("not compared"), "{line}");
}

#[test]
fn the_upstream_repository_defaults_to_this_crate() {
    assert!(upstream_repo().contains('/'), "{}", upstream_repo());
}
