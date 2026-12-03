//! The derivation against a scratch git repository: the shared fixture and
//! the `--self-test` sequence of `scripts/release-manager.sh`
//! (lines ~990–1160), where every commit class maps to its bump and the
//! publication, pending and rename gates each hold or release it.
//!
//! The fail-closed guards live in `derive_guards_tests.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use super::*;
use crate::release::version::release_eligible;
use tempfile::TempDir;

pub(super) const MANIFEST: &str = "\
[workspace]
members = [\"crates/do-harness\"]

[workspace.package]
version = \"0.3.0\"
edition = \"2021\"
";

pub(super) struct Fixture {
    // Kept alive for the whole test: the repository lives in it.
    _work: TempDir,
    /// The scratch repository root, under the tempdir.
    pub(super) root: PathBuf,
}

pub(super) fn git(root: &Path, args: &[&str]) {
    let status = crate::changes::git_command(root)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "self-test")
        .env("GIT_AUTHOR_EMAIL", "self-test@example.invalid")
        .env("GIT_COMMITTER_NAME", "self-test")
        .env("GIT_COMMITTER_EMAIL", "self-test@example.invalid")
        .status()
        .unwrap();
    assert!(status.success(), "git {} failed", args.join(" "));
}

pub(super) fn commit(root: &Path, message: &str) {
    git(root, &["commit", "-q", "--allow-empty", "-m", message]);
}

pub(super) fn set_version(root: &Path, version: &str) {
    let manifest = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let updated = text
        .lines()
        .map(|line| {
            if line.starts_with("version = ") {
                format!("version = \"{version}\"")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&manifest, updated + "\n").unwrap();
}

/// Applies the version the way the release pull request would, so the next rule
/// is measured from a clean baseline.
pub(super) fn release(root: &Path, version: &str) {
    set_version(root, version);
    commit(root, &format!("chore(release): v{version}"));
    git(root, &["tag", &format!("v{version}")]);
}

pub(super) fn fixture() -> Fixture {
    let work = TempDir::new().unwrap();
    let root = work.path().to_path_buf();
    git(&root, &["init", "-q", "-b", "main"]);
    git(
        &root,
        &["config", "user.email", "self-test@example.invalid"],
    );
    git(&root, &["config", "user.name", "self-test"]);
    std::fs::write(root.join("Cargo.toml"), MANIFEST).unwrap();
    git(&root, &["add", "-A"]);
    commit(&root, "chore: seed");
    git(&root, &["tag", "v0.3.0"]);
    Fixture { _work: work, root }
}

pub(super) fn expect(
    root: &Path,
    published: Option<&str>,
    want_bump: Bump,
    want_next: &str,
    what: &str,
) {
    let got = derive(root, "HEAD", published)
        .unwrap_or_else(|error| panic!("derive failed for {what}: {error:#}"));
    assert_eq!(got.bump, want_bump, "{what}: bump");
    assert_eq!(got.next.to_string(), want_next, "{what}: next");
}

pub(super) fn error_for(root: &Path, revision: &str, published: Option<&str>) -> String {
    match derive(root, revision, published) {
        Ok(_) => panic!("derive was expected to fail"),
        Err(error) => format!("{error:#}"),
    }
}

// One linear fixture that tags its way from 0.3.0 to 3.0.0 is the shape the
// script's own `--self-test` uses: each rule is measured from the clean
// baseline the previous one tagged, so splitting it would break the sequence.
#[allow(clippy::too_many_lines)]
#[test]
fn the_script_self_test_sequence_maps_every_commit_class_to_its_bump() {
    let fixture = fixture();
    let root = fixture.root.as_path();

    commit(root, "docs: explain the release gate");
    commit(root, "test(cli): cover the new flag");
    commit(root, "refactor(core): simplify the payload decoder");
    expect(
        root,
        None,
        Bump::None,
        "0.3.0",
        "docs, tests and refactors alone cut no release",
    );
    let got = derive(root, "HEAD", None).unwrap();
    assert!(
        !release_eligible(got.classification.release_worthy, got.bump, false),
        "non-release commits do not satisfy the batch threshold"
    );

    commit(root, "fix(db): close the write lock");
    expect(root, None, Bump::Patch, "0.3.1", "a fix cuts a patch");
    let got = derive(root, "HEAD", None).unwrap();
    // The report, field for field, in the script's key order.
    assert_eq!(
        got.render_text(),
        "current=0.3.0\nbasis=v0.3.0\ncommits=4\nrelease_worthy=1\nbreaking=false\n\
         feature=false\nfix=true\nnonconventional=false\nrename_unconfirmed=false\n\
         rename_path=\nbump=patch\nnext=0.3.1\n"
    );
    assert_eq!(
        got.render_json().unwrap(),
        "{\"current\":\"0.3.0\",\"basis\":\"v0.3.0\",\"commits\":4,\"release_worthy\":1,\
         \"breaking\":false,\"feature\":false,\"fix\":true,\"nonconventional\":false,\
         \"rename_unconfirmed\":false,\"rename_path\":\"\",\"bump\":\"patch\",\"next\":\"0.3.1\"}"
    );

    // The publication gate: absent is "not told", present-but-empty is a fact.
    expect(
        root,
        Some("v0.3.0"),
        Bump::Patch,
        "0.3.1",
        "a basis with a published release leaves the derivation alone",
    );
    expect(
        root,
        Some("v0.2.1"),
        Bump::PendingRelease,
        "0.3.0",
        "a basis whose release has not published proposes no new version",
    );
    expect(
        root,
        Some(""),
        Bump::PendingRelease,
        "0.3.0",
        "an empty published list is a fact: nothing has published",
    );
    expect(
        root,
        None,
        Bump::Patch,
        "0.3.1",
        "an absent published list means \"not told\"",
    );

    release(root, "0.3.1");
    commit(root, "feat(cli): add a status command");
    expect(
        root,
        None,
        Bump::Minor,
        "0.4.0",
        "a feature in a 0.y.z release cuts the minor",
    );
    commit(root, "fix(cli): handle an empty status");
    expect(
        root,
        None,
        Bump::Minor,
        "0.4.0",
        "a feature and a fix together cut the minor",
    );
    release(root, "0.4.0");

    commit(root, "perf(core): drop a full-tree scan");
    expect(root, None, Bump::Patch, "0.4.1", "perf cuts a patch");
    release(root, "0.4.1");

    commit(root, "Revert \"feat(cli): add a status command\"");
    expect(
        root,
        None,
        Bump::Patch,
        "0.4.2",
        "a non-conventional subject cuts a patch",
    );
    release(root, "0.4.2");

    commit(root, "FIX(core): mixed-case types still count");
    expect(
        root,
        None,
        Bump::Patch,
        "0.4.3",
        "the type is case-insensitive (spec §15)",
    );
    release(root, "0.4.3");

    commit(root, "docs: another note");
    expect(
        root,
        None,
        Bump::None,
        "0.4.3",
        "a conventional non-bumping type still cuts nothing",
    );

    expect(
        root,
        Some("v9.9.9"),
        Bump::None,
        "0.4.3",
        "nothing releasable stays none, even with an unpublished basis",
    );

    git(root, &["checkout", "-q", "-b", "side"]);
    commit(root, "docs: side note");
    git(root, &["checkout", "-q", "main"]);
    git(
        root,
        &[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge branch 'side'",
            "side",
        ],
    );
    expect(
        root,
        None,
        Bump::None,
        "0.4.3",
        "a merge commit is not a release change",
    );

    commit(root, "refactor(core)!: drop the legacy payload");
    expect(
        root,
        None,
        Bump::Minor,
        "0.5.0",
        "a breaking change in a 0.y.z release cuts the minor",
    );
    release(root, "0.5.0");

    commit(root, "fix(core): repair the payload decoder");
    commit(
        root,
        "fix(core): tighten the decoder\n\nBREAKING CHANGE: the decoder rejects truncated payloads",
    );
    expect(
        root,
        None,
        Bump::Minor,
        "0.6.0",
        "a BREAKING CHANGE footer is breaking",
    );
    release(root, "0.6.0");

    release(root, "1.2.3");
    commit(root, "feat(core): add a payload format");
    expect(
        root,
        None,
        Bump::Minor,
        "1.3.0",
        "a feature past 1.0 cuts the minor",
    );
    release(root, "1.3.0");

    commit(root, "feat(core)!: replace the payload format");
    expect(
        root,
        None,
        Bump::Major,
        "2.0.0",
        "breaking past 1.0 cuts the major, outranking a feature",
    );
    release(root, "2.0.0");

    set_version(root, "2.1.0");
    expect(
        root,
        None,
        Bump::Pending,
        "2.1.0",
        "an untagged workspace version is pending",
    );
    expect(
        root,
        Some("v9.9.9"),
        Bump::PendingRelease,
        "2.1.0",
        "an unfinished previous release holds a pending version",
    );
    expect(
        root,
        Some("v2.0.0"),
        Bump::Pending,
        "2.1.0",
        "a receipted basis leaves the pending version shippable",
    );
    release(root, "2.1.0");

    // The rename policy (issue #606).
    std::fs::create_dir_all(root.join("crates/do-harness/src/commands")).unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    std::fs::write(
        root.join("crates/do-harness/src/commands/status.rs"),
        "pub fn status() {}\n",
    )
    .unwrap();
    std::fs::write(root.join("tests/sample.rs"), "#[test] fn sample() {}\n").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "chore: seed rename fixtures"]);
    git(
        root,
        &[
            "mv",
            "crates/do-harness/src/commands/status.rs",
            "crates/do-harness/src/commands/info.rs",
        ],
    );
    git(
        root,
        &[
            "commit",
            "-qm",
            "refactor(cli): rename the status command to info",
        ],
    );
    let held = derive(root, "HEAD", None).unwrap();
    assert_eq!(
        held.bump,
        Bump::HeldRename,
        "an unconfirmed surface rename holds the release"
    );
    assert_eq!(held.next.to_string(), "2.1.0");
    assert!(held.rename.unconfirmed);
    assert_eq!(
        held.rename.path,
        "crates/do-harness/src/commands/status.rs -> crates/do-harness/src/commands/info.rs"
    );
    commit(
        root,
        "chore(ci): confirm the rename\n\nRename-Confirmed: reviewed by a maintainer",
    );
    expect(
        root,
        None,
        Bump::Major,
        "3.0.0",
        "a confirmed rename cuts a breaking bump",
    );
    release(root, "3.0.0");

    git(root, &["mv", "tests/sample.rs", "tests/case.rs"]);
    git(
        root,
        &["commit", "-qm", "refactor(tests): rename a fixture file"],
    );
    expect(
        root,
        None,
        Bump::None,
        "3.0.0",
        "an internal rename never triggers the hold",
    );
    commit(root, "fix(core): tighten the payload check");
    expect(
        root,
        None,
        Bump::Patch,
        "3.0.1",
        "normal release derivation resumes after an internal rename",
    );
}
