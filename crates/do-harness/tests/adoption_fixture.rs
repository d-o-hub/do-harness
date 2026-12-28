//! The shared adopter fixture for the existing-repository adoption group
//! (#919 + #682): one Cargo workspace with a custom `AGENTS.md`, an
//! unrelated skill, a lockfile and an existing workflow, exercised by
//! `init`, `doctor` and the release generator independently — adoption must
//! not require release automation, and release generation must not disturb
//! the adopted tree.
//!
//! Each test drives the real binary against the committed fixture, so the
//! proofs are about the surfaces an adopter sees: the plan before any write,
//! byte-identical idempotence, user text preserved as a conflict rather
//! than overwritten, a fresh checkout that verifies green with the pinned
//! CLI and flips red on a broken test, and a doctor that fails closed on a
//! vacuous sensor pack instead of returning a green result.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use tempfile::TempDir;

mod support;

use support::{clear_git_view, git, git_command, harness, run};

/// A Cargo workspace the release generator can derive a version from.
const WORKSPACE: &str = "\
[workspace]
members = [\"crates/app\"]

[workspace.package]
version = \"1.4.2\"
edition = \"2021\"
";

/// The member crate the workspace builds and publishes.
const MEMBER: &str = "\
[package]
name = \"acme-app\"
version.workspace = true
edition.workspace = true
";

/// A rustfmt-clean member with one passing test: the baseline's test gate
/// runs a real suite, and breaking it later is a genuine red.
const MEMBER_LIB: &str = "\
pub fn answer() -> u32 {
    42
}

#[cfg(test)]
mod tests {
    #[test]
    fn answer_is_stable() {
        assert_eq!(super::answer(), 42);
    }
}
";

/// The member's test, broken on demand by the fresh-checkout proof.
const MEMBER_LIB_BROKEN: &str = "\
pub fn answer() -> u32 {
    42
}

#[cfg(test)]
mod tests {
    #[test]
    fn answer_is_stable() {
        assert_eq!(super::answer(), 43);
    }
}
";

/// Repository-local instructions the adopter already owns; adoption must
/// report them as a conflict and preserve their bytes, never overwrite.
const CUSTOM_AGENTS: &str = "# Acme agent rules\n\nAll answers are 42.\n";

/// A skill the adopter already ships; the scaffold must leave it untouched.
const UNRELATED_SKILL: &str = "\
# deploy

Deploys the Acme app. See references/runbook.md.
";

/// A file the unrelated skill references.
const UNRELATED_SKILL_REFERENCE: &str = "The Acme deploy runbook.\n";

/// A workflow the adopter already runs; neither init nor the release
/// generator may touch it.
const UNRELATED_WORKFLOW: &str = "\
name: acme-ci
on: [push]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: echo building
";

/// The tracked CLI pin a fresh checkout verifies against.
const PIN: &str = "pin = 0.13.0\n";

/// The shared adopter fixture: files on disk and commands run against it.
struct Adopter {
    _dir: TempDir,
    root: PathBuf,
}

impl Adopter {
    /// A committed Cargo workspace an adopter already owns.
    fn committed() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let fixture = Self { _dir: dir, root };
        for (path, body) in [
            ("Cargo.toml", WORKSPACE),
            ("crates/app/Cargo.toml", MEMBER),
            ("crates/app/src/lib.rs", MEMBER_LIB),
            ("AGENTS.md", CUSTOM_AGENTS),
            (".agents/skills/deploy/SKILL.md", UNRELATED_SKILL),
            (
                ".agents/skills/deploy/references/runbook.md",
                UNRELATED_SKILL_REFERENCE,
            ),
            (".github/workflows/acme-ci.yml", UNRELATED_WORKFLOW),
            ("scripts/do-harness-version.txt", PIN),
        ] {
            fixture.write(path, body);
        }
        fixture.lockfile();
        git(&fixture.root, &["init", "-q", "-b", "main"]);
        fixture.commit("chore: seed the adopter repository");
        fixture
    }

    /// Writes `body` to `path`, creating parent directories.
    fn write(&self, path: &str, body: &str) {
        let target = self.root.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, body).unwrap();
    }

    /// Reads `path` back.
    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap()
    }

    /// Bytes of every path git tracks, the reviewable adoption surface.
    fn tracked_bytes(&self) -> BTreeMap<String, Vec<u8>> {
        let listed = git_command(&self.root)
            .args(["ls-files"])
            .output()
            .expect("git ls-files");
        assert!(listed.status.success(), "git ls-files failed");
        String::from_utf8_lossy(&listed.stdout)
            .lines()
            .filter(|line| !line.is_empty())
            .map(|path| {
                (
                    path.to_owned(),
                    std::fs::read(self.root.join(path)).unwrap(),
                )
            })
            .collect()
    }

    /// Commits the working tree with the fixture's pinned identity.
    fn commit(&self, message: &str) {
        git(&self.root, &["add", "-A"]);
        git(&self.root, &["commit", "-q", "-m", message]);
    }

    /// Generates the lockfile the adoption must not rewrite.
    fn lockfile(&self) {
        let mut cargo = Command::new("cargo");
        let command = clear_git_view(&mut cargo);
        command
            .env("CARGO_NET_OFFLINE", "true")
            .arg("generate-lockfile")
            .current_dir(&self.root);
        let output = command.output().expect("cargo generate-lockfile");
        assert!(
            output.status.success(),
            "cargo generate-lockfile failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// Runs the harness, returning `(exit code, stdout, stderr)`.
    fn native(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = harness(&self.root);
        command.args(args);
        run(&mut command)
    }

    /// Runs the harness and requires exit 0, returning `stdout`.
    fn ok(&self, args: &[&str]) -> String {
        let (code, stdout, stderr) = self.native(args);
        assert_eq!(code, Some(0), "{args:?} failed: {stderr}");
        stdout
    }

    /// Runs `init --format json`, requiring a green baseline.
    fn adopt(&self) -> Value {
        let stdout = self.ok(&["init", "--format", "json"]);
        serde_json::from_str(&stdout)
            .unwrap_or_else(|_| panic!("init stdout is not JSON: {stdout}"))
    }
}

/// A dry run plans the adoption, names the divergent `AGENTS.md` a conflict,
/// and writes nothing: the existing tree comes through byte-identical.
#[test]
fn dry_run_plans_adoption_without_touching_the_existing_tree() {
    let fixture = Adopter::committed();
    let before = fixture.tracked_bytes();

    let stdout = fixture.ok(&["init", "--dry-run", "--format", "json"]);
    let report: Value =
        serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("not JSON: {stdout}"));
    assert_eq!(report["dry_run"], Value::Bool(true));
    let conflicts = report["conflicts"].as_array().expect("conflicts");
    assert!(
        conflicts.iter().any(|path| path == "AGENTS.md"),
        "the divergent AGENTS.md must be planned as a conflict: {conflicts:?}"
    );
    let written = report["written"].as_array().expect("written");
    assert!(
        written.iter().any(|path| path == "do-harness.toml"),
        "the plan must name the config it would write: {written:?}"
    );
    assert!(
        !fixture.root.join("do-harness.toml").exists(),
        "a dry run wrote the config anyway"
    );

    assert_eq!(
        before,
        fixture.tracked_bytes(),
        "a dry run changed tracked files"
    );
    assert_eq!(fixture.read("AGENTS.md"), CUSTOM_AGENTS);
}

/// Applying adoption twice is byte-identical on the tracked tree, preserves
/// the adopter's `AGENTS.md` text as a reported conflict, and leaves the
/// lockfile and the existing workflow untouched.
#[test]
fn adoption_is_idempotent_and_preserves_user_files() {
    let fixture = Adopter::committed();
    let lockfile_before = fixture.read("Cargo.lock");
    let workflow_before = fixture.read(".github/workflows/acme-ci.yml");

    let report = fixture.adopt();
    let conflicts = report["conflicts"].as_array().expect("conflicts");
    assert!(
        conflicts.iter().any(|path| path == "AGENTS.md"),
        "divergent AGENTS.md must be reported, not silently overwritten: {conflicts:?}"
    );
    assert_eq!(fixture.read("AGENTS.md"), CUSTOM_AGENTS);
    assert_eq!(
        fixture.read(".agents/skills/deploy/SKILL.md"),
        UNRELATED_SKILL,
        "the adopter's unrelated skill must survive adoption"
    );
    assert_eq!(fixture.read("Cargo.lock"), lockfile_before);
    assert_eq!(
        fixture.read(".github/workflows/acme-ci.yml"),
        workflow_before
    );

    let snapshot = fixture.tracked_bytes();
    let second = fixture.adopt();
    let second_conflicts = second["conflicts"].as_array().expect("conflicts");
    assert!(
        second_conflicts.iter().any(|path| path == "AGENTS.md"),
        "the conflict must stay visible on re-apply: {second_conflicts:?}"
    );
    assert_eq!(
        snapshot,
        fixture.tracked_bytes(),
        "a second init changed tracked files"
    );
}

/// A fresh checkout of the adopted repository verifies green with the pinned
/// CLI, flips red when a Cargo test breaks, and leaves the lockfile and the
/// unrelated workflow unchanged through both; doctor reports the adopted
/// tree healthy and fails closed once the sensor pack is emptied.
#[test]
fn fresh_checkout_verifies_green_and_a_broken_test_fails() {
    let fixture = Adopter::committed();
    fixture.adopt();
    fixture.commit("chore: adopt do-harness");

    let checkout_dir = tempfile::tempdir().unwrap();
    let checkout = checkout_dir.path().join("acme");
    let checkout_arg = checkout.to_str().unwrap();
    let cloned = git_command(checkout_dir.path())
        .args(["clone", "-q", fixture.root.to_str().unwrap(), checkout_arg])
        .output()
        .expect("git clone");
    assert!(
        cloned.status.success(),
        "git clone failed: {}",
        String::from_utf8_lossy(&cloned.stderr)
    );
    // Normalized: git converts LF to CRLF on a Windows checkout, and the
    // pin's meaning is its version, not its bytes.
    let pin = std::fs::read_to_string(checkout.join("scripts/do-harness-version.txt"))
        .unwrap()
        .trim_end()
        .to_owned();
    assert_eq!(
        pin,
        PIN.trim_end(),
        "the tracked CLI pin must reach the fresh checkout"
    );

    let adopted = AdopterCheckout {
        root: checkout.clone(),
    };
    let lockfile_before = adopted.read("Cargo.lock");
    let workflow_before = adopted.read(".github/workflows/acme-ci.yml");

    let (green, stdout, stderr) = adopted.run(&["verify", "--only", "test", "--format", "json"]);
    assert_eq!(
        green,
        Some(0),
        "a fresh checkout must verify green:\nstdout: {stdout}\nstderr: {stderr}"
    );

    let doctor = adopted.ok(&["doctor"]);
    assert!(
        doctor.contains("sensor pack: non-empty"),
        "doctor must report the adopted sensor pack healthy: {doctor}"
    );

    std::fs::write(checkout.join("crates/app/src/lib.rs"), MEMBER_LIB_BROKEN).unwrap();
    let (red, stdout, stderr) = adopted.run(&["verify", "--only", "test", "--format", "json"]);
    assert_ne!(
        red,
        Some(0),
        "a broken Cargo test must fail the fresh checkout:\nstdout: {stdout}\nstderr: {stderr}"
    );
    let report: Value =
        serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("not JSON: {stdout}"));
    assert_eq!(report["ok"], Value::Bool(false));

    assert_eq!(adopted.read("Cargo.lock"), lockfile_before);
    assert_eq!(
        adopted.read(".github/workflows/acme-ci.yml"),
        workflow_before
    );

    // Emptying the sensor pack must fail closed: doctor reports a vacuous
    // pass instead of returning a green result over an unmeasured tree.
    std::fs::write(
        checkout.join("do-harness.toml"),
        "schema-version = 1\nlanguage = \"generic\"\n\n[hooks]\npre-commit = []\npre-push = []\n",
    )
    .unwrap();
    let (code, stdout, stderr) = adopted.run(&["doctor"]);
    assert_ne!(code, Some(0), "doctor must fail on an empty sensor pack");
    assert!(
        stdout.contains("sensor pack: empty") || stderr.contains("vacuous pass"),
        "doctor must name the empty sensor pack:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

/// The adopter's tree around a fresh checkout: commands run against a clone.
struct AdopterCheckout {
    root: PathBuf,
}

impl AdopterCheckout {
    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = harness(&self.root);
        command.env("DO_HARNESS_BIN", env!("CARGO_BIN_EXE_do-harness"));
        command.args(args);
        run(&mut command)
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, stdout, stderr) = self.run(args);
        assert_eq!(code, Some(0), "{args:?} failed: {stderr}");
        stdout
    }
}

/// The release generator runs separately on the same fixture: a dry run
/// writes nothing, a real run adds its workflows and the `[release]` table
/// beside the adopter's own config and workflow, and a second run changes
/// nothing — release generation stays an option adoption does not require.
#[test]
fn release_scaffold_is_optional_and_separate_on_the_adopted_fixture() {
    let fixture = Adopter::committed();
    fixture.adopt();
    let config_after_adoption = fixture.read("do-harness.toml");
    let workflow_before = fixture.read(".github/workflows/acme-ci.yml");

    let dry = fixture.ok(&["release", "scaffold", "--dry-run"]);
    assert!(
        dry.contains("version: 1.4.2"),
        "the dry run must name the derived version: {dry}"
    );
    assert!(
        !fixture.root.join(".github/workflows/release.yml").exists(),
        "a dry run wrote the release workflow anyway"
    );
    assert_eq!(
        fixture.read("do-harness.toml"),
        config_after_adoption,
        "a dry run appended the [release] table anyway"
    );

    let stdout = fixture.ok(&["release", "scaffold"]);
    for created in [
        "created .github/workflows/release.yml",
        "created .github/workflows/auto-release.yml",
    ] {
        assert!(stdout.contains(created), "missing '{created}': {stdout}");
    }
    assert!(
        stdout.contains("appended do-harness.toml"),
        "the adopter's existing config must be appended, not replaced: {stdout}"
    );
    let config = fixture.read("do-harness.toml");
    assert!(
        config.contains("[release]") && config.contains("kind = \"cargo-workspace-version\""),
        "the resulting release configuration must declare the derived source:\n{config}"
    );
    assert!(
        config.contains("name = \"test\""),
        "the adopted sensors must survive the [release] append:\n{config}"
    );
    assert_eq!(
        fixture.read(".github/workflows/acme-ci.yml"),
        workflow_before,
        "the adopter's existing workflow must survive release generation"
    );

    let again = fixture.ok(&["release", "scaffold"]);
    assert!(
        again.contains("unchanged .github/workflows/release.yml"),
        "a second run must change nothing: {again}"
    );
    assert_eq!(
        config.matches("[release]").count(),
        1,
        "a second run appended the [release] table again"
    );
}
