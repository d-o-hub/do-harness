//! Parity and policy fixtures for the native release derivation (#679).
//!
//! `scripts/release-manager.sh` stays the reference while `prepare` and
//! `eligible` are unported, so every fixture here drives both implementations on
//! the same repository and requires byte-identical output. The bump table, the
//! rename hold, the pending-release gate, and the fail-closed guards are the
//! script's `--self-test` cases; the parity half is Unix-only because the
//! reference is a `bash` script, while the policy assertions run everywhere.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "release_derive/fixture.rs"]
mod fixture;
mod support;

use fixture::{Fixture, SEED, eligible_args, manifest};

#[test]
fn every_commit_class_maps_to_its_bump() {
    let fixture = Fixture::new(SEED);

    fixture.commit("docs: explain the release gate");
    fixture.commit("test(cli): cover the new flag");
    fixture.commit("refactor(core): simplify the payload decoder");
    fixture.expect(
        "docs, tests and refactors alone cut no release",
        "none",
        "0.3.0",
        None,
    );

    fixture.commit("fix(db): close the write lock");
    fixture.expect("a fix cuts a patch", "patch", "0.3.1", None);

    fixture.expect(
        "a basis with a published release leaves the derivation alone",
        "patch",
        "0.3.1",
        Some("v0.3.0"),
    );
    fixture.expect(
        "a basis whose release has not published proposes no new version",
        "pending-release",
        "0.3.0",
        Some("v0.2.1"),
    );
    fixture.expect(
        "an empty published list is a fact: nothing has published",
        "pending-release",
        "0.3.0",
        Some(""),
    );
    fixture.expect(
        "absent --published means \"not told\", so the gate stays inert",
        "patch",
        "0.3.1",
        None,
    );

    fixture.release("0.3.1");
    fixture.commit("feat(cli): add a status command");
    fixture.expect(
        "a feature in a 0.y.z release cuts the minor",
        "minor",
        "0.4.0",
        None,
    );
    fixture.commit("fix(cli): handle an empty status");
    fixture.expect(
        "a feature and a fix together cut the minor",
        "minor",
        "0.4.0",
        None,
    );

    fixture.release("0.4.0");
    fixture.commit("perf(core): drop a full-tree scan");
    fixture.expect("perf cuts a patch", "patch", "0.4.1", None);

    fixture.release("0.4.1");
    fixture.commit("Revert \"feat(cli): add a status command\"");
    fixture.expect(
        "a non-conventional subject cuts a patch",
        "patch",
        "0.4.2",
        None,
    );

    fixture.release("0.4.2");
    fixture.commit("FIX(core): mixed-case types still count");
    fixture.expect("the type is case-insensitive", "patch", "0.4.3", None);

    fixture.release("0.4.3");
    fixture.commit("docs: another note");
    fixture.expect(
        "a conventional non-bumping type still cuts nothing",
        "none",
        "0.4.3",
        None,
    );
    fixture.expect(
        "nothing releasable stays none, even with an unpublished basis",
        "none",
        "0.4.3",
        Some("v9.9.9"),
    );
}

#[test]
fn merges_footers_and_breaking_markers_are_classified() {
    let fixture = Fixture::new(SEED);

    fixture.git(&["checkout", "-q", "-b", "side"]);
    fixture.commit("docs: side note");
    fixture.git(&["checkout", "-q", "main"]);
    fixture.git(&[
        "merge",
        "-q",
        "--no-ff",
        "-m",
        "Merge branch 'side'",
        "side",
    ]);
    fixture.expect(
        "a merge commit is not a release change",
        "none",
        "0.3.0",
        None,
    );

    fixture.commit("refactor(core)!: drop the legacy payload");
    fixture.expect(
        "a breaking change in a 0.y.z release cuts the minor",
        "minor",
        "0.4.0",
        None,
    );
    fixture.release("0.4.0");

    fixture.commit("fix(core): repair the payload decoder");
    fixture.commit(
        "fix(core): tighten the decoder\n\nBREAKING CHANGE: the decoder rejects truncated payloads",
    );
    fixture.expect(
        "a BREAKING CHANGE footer is breaking",
        "minor",
        "0.5.0",
        None,
    );
    fixture.release("0.5.0");

    fixture.release("1.2.3");
    fixture.commit("feat(core): add a payload format");
    fixture.expect("a feature past 1.0 cuts the minor", "minor", "1.3.0", None);
    fixture.release("1.3.0");

    fixture.commit("feat(core)!: replace the payload format");
    fixture.expect(
        "breaking past 1.0 cuts the major, outranking a feature",
        "major",
        "2.0.0",
        None,
    );
    fixture.release("2.0.0");
}

#[test]
fn an_untagged_version_is_pending_and_the_gate_outranks_it() {
    let fixture = Fixture::new("2.0.0");
    fixture.write("Cargo.toml", &manifest("2.1.0"));
    fixture.commit("chore(release): v2.1.0");

    fixture.expect(
        "an untagged workspace version is pending",
        "pending",
        "2.1.0",
        None,
    );
    fixture.expect(
        "an unfinished previous release holds a pending version",
        "pending-release",
        "2.1.0",
        Some("v9.9.9"),
    );
    fixture.expect(
        "a receipted basis leaves the pending version shippable",
        "pending",
        "2.1.0",
        Some("v2.0.0"),
    );
}

#[test]
fn zero_zero_releases_stay_on_patches() {
    let fixture = Fixture::new("0.0.3");
    fixture.commit("feat(core): add a payload format");
    fixture.expect(
        "0.0.x stays on patches for a feature",
        "patch",
        "0.0.4",
        None,
    );

    fixture.release("0.0.4");
    fixture.commit("feat(core)!: replace the payload format");
    fixture.expect(
        "0.0.x stays on patches for a breaking change",
        "patch",
        "0.0.5",
        None,
    );
}

#[test]
fn an_unconfirmed_surface_rename_holds_the_release() {
    let fixture = Fixture::new("2.0.0");

    fixture.write(
        "crates/do-harness/src/commands/status.rs",
        "pub fn status() {}\n",
    );
    fixture.write("tests/sample.rs", "#[test] fn sample() {}\n");
    fixture.commit("chore: seed rename fixtures");
    fixture.git(&[
        "mv",
        "crates/do-harness/src/commands/status.rs",
        "crates/do-harness/src/commands/info.rs",
    ]);
    fixture.commit("refactor(cli): rename the status command to info");

    let derivation = fixture.derivation(None);
    assert_eq!(derivation["bump"], "held-rename");
    assert_eq!(derivation["next"], "2.0.0");
    assert_eq!(derivation["rename_unconfirmed"], true);
    assert_eq!(
        derivation["rename_path"],
        "crates/do-harness/src/commands/status.rs -> crates/do-harness/src/commands/info.rs"
    );
    fixture.parity(None, "an unconfirmed surface rename holds the release");

    fixture.commit("chore(ci): confirm the rename\n\nRename-Confirmed: reviewed by a maintainer");
    fixture.expect(
        "a confirmed rename cuts a breaking bump",
        "major",
        "3.0.0",
        None,
    );

    fixture.release("3.0.0");
    fixture.git(&["mv", "tests/sample.rs", "tests/case.rs"]);
    fixture.commit("refactor(tests): rename a fixture file");
    fixture.expect(
        "an internal rename never triggers the hold",
        "none",
        "3.0.0",
        None,
    );

    fixture.commit("fix(core): tighten the payload check");
    fixture.expect(
        "normal derivation resumes after an internal rename",
        "patch",
        "3.0.1",
        None,
    );
}

#[test]
fn the_guards_fail_closed_and_never_read_as_a_bump() {
    let fixture = Fixture::new("1.0.0");

    let (code, _, stderr) = fixture.native(&["release", "status", "--ref", "no-such-ref"]);
    assert_eq!(code, Some(1), "an unresolvable ref must fail");
    assert!(
        stderr.contains("cannot resolve ref"),
        "the refusal must name the ref: {stderr}"
    );

    fixture.write("Cargo.toml", &manifest("0.9.0"));
    let (code, _, stderr) = fixture.native(&["release", "status"]);
    assert_eq!(code, Some(1), "a manifest behind the newest tag must fail");
    assert!(
        stderr.contains("behind the newest release tag"),
        "the refusal must name the inconsistency: {stderr}"
    );

    fixture.write("Cargo.toml", &manifest("2.1.0-beta"));
    let (code, _, stderr) = fixture.native(&["release", "status"]);
    assert_eq!(code, Some(1), "a malformed version must fail");
    assert!(
        stderr.contains("is not a MAJOR.MINOR.PATCH version"),
        "the refusal must name the version guard: {stderr}"
    );

    fixture.write("Cargo.toml", "[workspace]\nmembers = []\n");
    let (code, _, stderr) = fixture.native(&["release", "status"]);
    assert_eq!(code, Some(1), "a manifest without a version must fail");
    assert!(
        stderr.contains("cannot read [workspace.package].version"),
        "the refusal must name the missing key: {stderr}"
    );
}

/// Counts on both sides of the batch threshold, plus the boundary itself.
const COUNTS: [&str; 6] = ["0", "1", "2", "3", "4", "30"];

/// Every bump class the gate accepts.
const BUMPS: [&str; 3] = ["major", "minor", "patch"];

/// The threshold the reference documents: three release-worthy commits.
const THRESHOLD: u32 = 3;

#[test]
fn the_batch_threshold_gates_every_bump_class_alike() {
    let fixture = Fixture::new(SEED);
    for count in COUNTS {
        for bump in BUMPS {
            let want = count.parse::<u32>().unwrap() >= THRESHOLD;
            let (code, stdout, stderr) = fixture.native(&eligible_args(count, bump, false));
            assert_eq!(code, Some(0), "{count} at {bump} failed: {stderr}");
            assert_eq!(stdout, format!("{want}\n"), "{count} at {bump}");
        }
    }
}

#[test]
fn force_bypasses_the_threshold_and_json_reports_the_verdict() {
    let fixture = Fixture::new(SEED);
    let (code, stdout, stderr) = fixture.native(&eligible_args("0", "patch", true));
    assert_eq!(code, Some(0), "--force failed: {stderr}");
    assert_eq!(stdout, "true\n", "--force must bypass the threshold");

    let (code, stdout, stderr) =
        fixture.native(&["release", "eligible", "3", "minor", "--format", "json"]);
    assert_eq!(code, Some(0), "--format json failed: {stderr}");
    assert_eq!(stdout, "{\"eligible\":true}\n");

    let (code, stdout, _) =
        fixture.native(&["release", "eligible", "2", "minor", "--format", "json"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "{\"eligible\":false}\n");
}

#[test]
fn the_gate_refuses_a_count_or_a_bump_it_cannot_answer() {
    let fixture = Fixture::new(SEED);
    for count in ["", "abc", "3a", "1.5", " 3"] {
        let (code, _, stderr) = fixture.native(&eligible_args(count, "patch", false));
        assert_eq!(code, Some(1), "'{count}' must be refused");
        assert!(
            stderr.contains("commit count"),
            "the refusal must name the count: {stderr}"
        );
    }

    // A leading dash is argv, not a value: the argument parser answers first,
    // and `2` is the documented exit for a usage error.
    let (code, _, _) = fixture.native(&["release", "eligible", "-1", "patch"]);
    assert_eq!(code, Some(2), "a negative count is a usage error");
    for bump in ["none", "pending", "pending-release", "held-rename", ""] {
        let (code, _, stderr) = fixture.native(&eligible_args("9", bump, false));
        assert_eq!(code, Some(1), "'{bump}' must be refused");
        assert!(
            stderr.contains("must be major, minor, or patch"),
            "the refusal must name the bump: {stderr}"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_gate_answers_exactly_as_the_reference_does() {
    let fixture = Fixture::new(SEED);
    for count in COUNTS {
        for bump in BUMPS {
            for force in [false, true] {
                let args = eligible_args(count, bump, force);
                let (code, stdout, stderr) = fixture.native(&args);
                assert_eq!(code, Some(0), "{args:?}: native failed: {stderr}");
                let (script_code, script_stdout, script_stderr) = fixture.script_run(&args);
                assert_eq!(
                    script_code,
                    Some(0),
                    "{args:?}: reference failed: {script_stderr}"
                );
                assert_eq!(stdout, script_stdout, "{args:?}: verdict differs");
            }
        }
    }
    for (count, bump) in [
        ("abc", "patch"),
        ("3a", "minor"),
        ("9", "none"),
        ("9", "pending"),
    ] {
        let args = eligible_args(count, bump, false);
        let (code, _, stderr) = fixture.native(&args);
        let (script_code, _, script_stderr) = fixture.script_run(&args);
        assert_eq!(code, Some(1), "{args:?}: native must refuse");
        assert_eq!(
            script_code,
            Some(1),
            "{args:?}: reference must refuse too: {script_stderr}"
        );
        assert_eq!(
            stderr,
            script_stderr.replace("release-manager: ", "error: "),
            "{args:?}: refusal differs"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_reference_script_refuses_the_same_inputs() {
    let fixture = Fixture::new("1.0.0");

    let (code, _, stderr) = fixture.script_run(&["release", "status", "--ref", "no-such-ref"]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("cannot resolve ref"), "{stderr}");

    fixture.write("Cargo.toml", &manifest("0.9.0"));
    let (code, _, stderr) = fixture.script_run(&["release", "status"]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("behind the newest release tag"), "{stderr}");
}
