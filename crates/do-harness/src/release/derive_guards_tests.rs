//! The derivation's fail-closed guards, mirroring the `--self-test` refusals
//! of `scripts/release-manager.sh`: a manifest behind the newest tag, a
//! malformed or missing workspace version, an unresolvable ref, and a bogus
//! range that must not read as `bump=none`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::release::classify::Classification;
use crate::release::version::Version;
use tempfile::TempDir;

use super::tests::{MANIFEST, commit, error_for, fixture, git, release, set_version};

#[test]
fn zero_zero_x_stays_on_patches_even_for_breaking_changes() {
    // `0.0.x` cannot be reached by a linear fixture that already tagged 2.0.0,
    // so the pure rule is driven directly, as the script does.
    let class = Classification {
        breaking: true,
        feature: true,
        ..Classification::default()
    };
    assert_eq!(
        decide_bump(
            Version {
                major: 0,
                minor: 0,
                patch: 4
            },
            &class
        ),
        Bump::Patch
    );
}

#[test]
fn a_manifest_behind_the_newest_tag_fails_closed() {
    let fixture = fixture();
    let root = fixture.root.as_path();
    release(root, "0.3.1");
    set_version(root, "0.3.0");
    let error = error_for(root, "HEAD", None);
    assert!(
        error.contains("is behind the newest release tag v0.3.1"),
        "the guard must name the tag, got: {error}"
    );
}

#[test]
fn a_malformed_workspace_version_is_refused() {
    let fixture = fixture();
    let root = fixture.root.as_path();
    set_version(root, "3.0.0-beta");
    let error = error_for(root, "HEAD", None);
    assert!(
        error.contains("'3.0.0-beta' is not a MAJOR.MINOR.PATCH version"),
        "a malformed value must be refused, not read as its numeric prefix: {error}"
    );
}

#[test]
fn a_missing_workspace_version_fails_closed() {
    let work = TempDir::new().unwrap();
    let root = work.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "t@t"]);
    git(root, &["config", "user.name", "t"]);
    std::fs::write(root.join("main.rs"), "fn main() {}\n").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "chore: seed"]);
    let error = error_for(root, "HEAD", None);
    assert!(
        error.contains("failed to read"),
        "a missing manifest must fail, got: {error}"
    );
}

#[test]
fn an_unresolvable_ref_is_refused() {
    let fixture = fixture();
    let root = fixture.root.as_path();
    for bad in ["no-such-ref", "HEAD^{tree}"] {
        let error = error_for(root, bad, None);
        assert!(
            error.contains(&format!("cannot resolve ref '{bad}'")),
            "the ref must be refused by name: {error}"
        );
    }
}

#[test]
fn a_bogus_range_fails_closed_instead_of_deriving_none() {
    let fixture = fixture();
    let root = fixture.root.as_path();
    let count = commit_count(root, "v0.3.0..no-such-ref")
        .expect_err("a bogus range must not produce a count");
    assert!(
        count.to_string().contains("cannot count commits in range"),
        "got: {count:#}"
    );
    let log = commit_log(root, "v0.3.0..no-such-ref")
        .expect_err("a bogus range must not produce a history");
    assert!(
        log.to_string()
            .contains("cannot read commit subjects and bodies in range"),
        "got: {log:#}"
    );
}

#[test]
fn a_repository_with_no_tags_derives_from_the_whole_history() {
    let work = TempDir::new().unwrap();
    let root = work.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "t@t"]);
    git(root, &["config", "user.name", "t"]);
    std::fs::write(root.join("Cargo.toml"), MANIFEST).unwrap();
    git(root, &["add", "-A"]);
    commit(root, "chore: seed");
    commit(root, "feat(cli): add a status command");
    let got = derive(root, "HEAD", None).unwrap();
    assert_eq!(got.basis, None);
    assert_eq!(got.commits, 2);
    // The whole history is the range, but the version has no tag, so the
    // missing step is a tag — the script's `pending`, not a bump on top of an
    // untagged version.
    assert_eq!(got.bump, Bump::Pending);
    assert_eq!(got.next.to_string(), "0.3.0");
    assert!(got.render_text().contains("basis=none\n"));
    assert!(got.render_json().unwrap().contains("\"basis\":\"none\""));
}
