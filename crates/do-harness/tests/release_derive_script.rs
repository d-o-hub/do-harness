//! Parity: the standalone derivation script and the native CLI agree (#917).
//!
//! `scripts/release-derive.sh` is the copyable answer to the bootstrap
//! problem the issue records: a repository without the do-harness CLI can
//! still derive its next version. Parity is what makes the copy safe — the
//! script is not a reimplementation of a policy, it is a second rendering of
//! the same one — so every derivation the native fixtures cover is replayed
//! here against both implementations and their reports must match exactly.
//! The one deliberate divergence is asserted too: a `[release]` table in
//! `do-harness.toml` is the CLI's contract, so the script refuses it instead
//! of half-reading it.

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

#[path = "release_derive/fixture.rs"]
mod fixture;
mod support;

use std::path::PathBuf;

use fixture::{Fixture, SEED, manifest};
use serde_json::Value;
use support::run;

/// The standalone script, resolved from the checkout the tests run in.
fn script_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/release-derive.sh")
}

impl Fixture {
    /// Runs the standalone script, returning `(exit code, stdout, stderr)`.
    fn script(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = support::bin::bash();
        support::isolate_command(&mut command);
        command.arg(script_path()).arg("--root").arg(&self.root);
        command.args(args);
        run(&mut command)
    }

    /// Asserts the script and the native CLI derive the same report.
    fn parity(&self, label: &str, published: Option<&str>) {
        let native = self.derivation(published);
        let mut args = vec!["next", "--format", "json"];
        if let Some(list) = published {
            args.extend(["--published", list]);
        }
        let (code, stdout, stderr) = self.script(&args);
        assert_eq!(
            code,
            Some(0),
            "{label}: the standalone derivation failed: {stderr}"
        );
        let script: Value = serde_json::from_str(&stdout)
            .unwrap_or_else(|error| panic!("{label}: the script is not JSON ({error}): {stdout}"));
        assert_eq!(script, native, "{label}: the script and the CLI disagree");
    }

    /// Applies `version` and tags it, asserting both derivations agree on it.
    fn release_parity(&self, version: &str) {
        self.release(version);
        self.parity(&format!("released v{version}"), None);
    }
}

#[test]
fn the_script_and_the_cli_derive_the_same_versions() {
    let fixture = Fixture::new(SEED);

    fixture.parity("the seeded release is a fact", None);
    fixture.commit("docs: explain the release gate");
    fixture.commit("test(cli): cover the new flag");
    fixture.parity("docs, tests and refactors cut nothing", None);

    fixture.commit("fix(db): close the write lock");
    fixture.parity("a fix cuts a patch", None);
    fixture.parity("a published basis leaves the patch alone", Some("v0.3.0"));
    fixture.parity("an unpublished basis holds the derivation", Some("v0.2.1"));
    fixture.parity("an empty published list is a fact", Some(""));

    fixture.release_parity("0.3.1");
    fixture.commit("feat(cli): add a status command");
    fixture.commit("fix(cli): handle an empty status");
    fixture.parity("a feature and a fix cut the minor", None);

    fixture.release_parity("0.4.0");
    fixture.commit("perf(core): drop a full-tree scan");
    fixture.parity("perf cuts a patch", None);

    fixture.release_parity("0.4.1");
    fixture.commit("Revert \"feat(cli): add a status command\"");
    fixture.parity("a non-conventional subject cuts a patch", None);

    fixture.release_parity("0.4.2");
    fixture.commit("FIX(core): mixed-case types still count");
    fixture.parity("the type is case-insensitive", None);

    fixture.release_parity("0.4.3");
    fixture.commit("docs: another note");
    fixture.parity("nothing releasable stays none", None);
    fixture.parity("none holds even with an unpublished basis", Some("v9.9.9"));

    fixture.release_parity("0.5.0");
    fixture.commit("fix(core): repair the payload decoder");
    fixture.commit(
        "fix(core): tighten the decoder\n\nBREAKING CHANGE: the decoder rejects truncated payloads",
    );
    fixture.parity("a BREAKING CHANGE footer is breaking", None);

    fixture.release_parity("1.2.3");
    fixture.commit("feat(core)!: replace the payload format");
    fixture.parity("breaking past 1.0 cuts the major", None);
}

#[test]
fn the_script_and_the_cli_hold_the_same_renames() {
    let fixture = Fixture::new("2.0.0");

    fixture.write(
        "crates/do-harness/src/commands/status.rs",
        "pub fn status() {}\n",
    );
    fixture.commit("chore: seed rename fixtures");
    fixture.git(&[
        "mv",
        "crates/do-harness/src/commands/status.rs",
        "crates/do-harness/src/commands/info.rs",
    ]);
    fixture.commit("refactor(cli): rename the status command to info");
    fixture.parity("an unconfirmed rename holds both derivations", None);

    fixture.commit("chore(ci): confirm the rename\n\nRename-Confirmed: reviewed by a maintainer");
    fixture.parity("a confirmed rename cuts the major in both", None);

    fixture.release_parity("3.0.0");
    fixture.write("tests/sample.rs", "#[test] fn sample() {}\n");
    fixture.commit("chore: seed an internal fixture");
    fixture.git(&["mv", "tests/sample.rs", "tests/case.rs"]);
    fixture.commit("refactor(tests): rename a fixture file");
    fixture.parity("an internal rename holds neither", None);
}

#[test]
fn the_script_and_the_cli_answer_the_same_eligibility() {
    for count in ["0", "2", "3", "9"] {
        for bump in ["major", "minor", "patch"] {
            for force in [false, true] {
                let fixture = Fixture::new(SEED);
                let native_args = fixture::eligible_args(count, bump, force);
                let (code, expected, stderr) = fixture.native(&native_args);
                assert_eq!(code, Some(0), "native eligible failed: {stderr}");
                let mut script_args = vec!["eligible", count, bump];
                if force {
                    script_args.push("--force");
                }
                let (code, actual, stderr) = fixture.script(&script_args);
                assert_eq!(
                    code,
                    Some(0),
                    "script eligible {count}/{bump}/{force} failed: {stderr}"
                );
                assert_eq!(
                    actual, expected,
                    "eligibility differs for {count}/{bump}/{force}"
                );
            }
        }
    }
}

#[test]
fn the_script_refuses_a_release_table_and_reads_the_version_file() {
    let fixture = Fixture::new(SEED);
    fixture.write("do-harness.toml", "[release]\ntargets = []\n");
    fixture.commit("chore: declare a release table");
    let (code, _stdout, stderr) = fixture.script(&["next"]);
    assert_ne!(code, Some(0), "the script must refuse a [release] table");
    assert!(
        stderr.contains("[release] table"),
        "the refusal names the contract: {stderr}"
    );

    let version_file = Fixture::new(SEED);
    version_file.write("VERSION", "1.4.2\n");
    version_file.write("Cargo.toml", &manifest("0.0.1"));
    version_file.commit("chore: seed a VERSION file");
    let (code, stdout, stderr) = version_file.script(&["next", "--format", "json"]);
    assert_eq!(
        code,
        Some(0),
        "the VERSION file derivation failed: {stderr}"
    );
    let report: Value = serde_json::from_str(&stdout).expect("the report is JSON");
    assert_eq!(report["current"], "1.4.2");
    assert_eq!(report["bump"], "pending");
}
