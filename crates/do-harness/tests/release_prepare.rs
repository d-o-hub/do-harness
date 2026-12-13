//! Parity and guard fixtures for the native `release prepare` (#824).
//!
//! The managed file set now arrives as the `[release]` table, so the property
//! under test is two-sided: every configured file changes, and everything else
//! does not. The reference script still owns the same tree by hard-coded path, so
//! the strongest check is to run both and compare the results byte for byte —
//! that half is Unix-only, while the guard assertions run everywhere.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "release_prepare/fixture.rs"]
mod fixture;
mod support;

use fixture::{Fixture, SEED};

/// The version a prepared fixture moves to.
const NEXT: &str = "1.2.4";

#[test]
fn prepare_rewrites_every_configured_surface() {
    let fixture = Fixture::new();
    let (code, stdout, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(0), "prepare failed: {stderr}");
    assert_eq!(stdout, format!("applied {NEXT} (was {SEED})\n"));

    assert!(
        fixture
            .read("Cargo.toml")
            .contains(&format!("version = \"{NEXT}\""))
    );
    assert!(
        fixture.read("crates/app/Cargo.toml").contains(&format!(
            "do-harness-types = {{ path = \"../types\", version = \"{NEXT}\" }}"
        )),
        "the intra-workspace pin must move with the workspace version"
    );
    assert!(
        fixture
            .read("integrations/npm/package.json")
            .contains(&format!("\"version\": \"{NEXT}\""))
    );
    assert!(
        fixture
            .read("integrations/npm/package.json")
            .contains(&format!("\"do-harness-linux-x64\": \"{NEXT}\"")),
        "the platform pin must move with the version"
    );
    assert!(
        fixture
            .read("integrations/npm/platforms/linux-x64/package.json")
            .contains(&format!("\"version\": \"{NEXT}\""))
    );
    assert!(
        fixture
            .read("integrations/sdk-python/do_harness_sdk/_version.py")
            .contains(&format!("__version__ = \"{NEXT}\""))
    );
    assert!(
        fixture
            .read("README.md")
            .contains(&format!("--version v{NEXT}"))
    );
}

#[test]
fn prepare_leaves_everything_it_does_not_own_alone() {
    let fixture = Fixture::new();
    let (code, _, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(0), "prepare failed: {stderr}");

    assert!(
        fixture
            .read("Cargo.toml")
            .contains("rust-version = \"1.85\""),
        "a version keyword inside another key must not be rewritten"
    );
    assert!(
        fixture
            .read("crates/app/Cargo.toml")
            .contains("libsql = { package = \"do-harness-libsql\", version = \"0.9.30\" }"),
        "the vendored alias keeps its own version"
    );
    assert!(
        fixture
            .read("crates/inner/Cargo.toml")
            .contains("version = \"0.1.0\""),
        "a crate outside the configured globs keeps its version"
    );
    assert!(
        fixture
            .read("integrations/npm/package.json")
            .contains("\"left-pad\": \"1.0.0\""),
        "a dependency outside the key globs keeps its pin"
    );
    assert!(
        fixture.read("README.md").contains("install.sh | sh\n"),
        "an unpinned install line keeps its shape"
    );
}

#[test]
fn prepare_is_idempotent_and_refuses_a_lesser_version() {
    let fixture = Fixture::new();
    let (code, _, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(0), "first prepare failed: {stderr}");

    let (code, stdout, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(0), "a re-run must not fail: {stderr}");
    assert_eq!(stdout, format!("workspace is already at {NEXT}\n"));

    let (code, _, stderr) = fixture.prepare_skipping_steps(SEED);
    assert_eq!(code, Some(1), "a lesser version must be refused");
    assert!(
        stderr.contains("does not supersede"),
        "the refusal must name the rule: {stderr}"
    );

    for malformed in ["2.1", "2.1.0-rc1", "v2.1.0", ""] {
        let (code, _, stderr) = fixture.prepare_skipping_steps(malformed);
        assert_eq!(code, Some(1), "'{malformed}' must be refused");
        assert!(
            stderr.contains("MAJOR.MINOR.PATCH"),
            "the refusal must name the version guard: {stderr}"
        );
    }
}

#[test]
fn dry_run_reports_without_writing() {
    let fixture = Fixture::new();
    let before = fixture.read("Cargo.toml");
    let (code, stdout, stderr) = fixture.prepare(&[NEXT, "--dry-run"]);
    assert_eq!(code, Some(0), "dry run failed: {stderr}");
    assert!(stdout.starts_with(&format!("would apply {NEXT} (was {SEED})\n")));
    assert!(
        stdout.contains("Cargo.toml"),
        "the plan names its files: {stdout}"
    );
    assert_eq!(
        fixture.read("Cargo.toml"),
        before,
        "a dry run writes nothing"
    );
}

#[test]
fn a_declared_step_runs_and_a_missing_program_fails_closed() {
    let fixture = Fixture::new();
    fixture.write(
        "do-harness.toml",
        &fixture.read("do-harness.toml").replace(
            "command = [\"true\"]",
            "command = [\"do-harness-not-installed\"]",
        ),
    );
    let (code, _, stderr) = fixture.prepare(&[NEXT, "--no-lock"]);
    assert_eq!(code, Some(1), "an unrunnable declared step must fail");
    assert!(
        stderr.contains("man-page"),
        "the failure must name the step: {stderr}"
    );

    let (code, _, stderr) = fixture.prepare(&[NEXT, "--no-lock", "--no-man"]);
    assert_eq!(code, Some(0), "a skipped step must not run: {stderr}");
}

#[test]
fn a_repository_without_targets_is_refused_rather_than_guessed() {
    let fixture = Fixture::new();
    fixture.write("do-harness.toml", "schema-version = 1\n");
    let (code, _, stderr) = fixture.prepare(&[NEXT]);
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains("no [release] targets configured"),
        "the refusal must name the missing declaration: {stderr}"
    );
}

#[test]
fn a_target_that_matches_nothing_is_refused() {
    let fixture = Fixture::new();
    fixture.write(
        "do-harness.toml",
        &fixture.read("do-harness.toml").replace(
            "path = \"integrations/sdk-python/do_harness_sdk/_version.py\"",
            "path = \"integrations/sdk-python/do_harness_sdk/_missing.py\"",
        ),
    );
    let (code, _, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(1));
    assert!(
        stderr.contains("matched no file"),
        "the refusal must name the target: {stderr}"
    );
}

#[test]
fn targets_that_disagree_about_the_current_version_are_refused() {
    let fixture = Fixture::new();
    fixture.write(
        "integrations/sdk-python/do_harness_sdk/_version.py",
        "__version__ = \"9.9.9\"\n",
    );
    let (code, _, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(1), "a split baseline is an inconsistency");
    assert!(
        stderr.contains("disagree about the current version"),
        "the refusal must name both values: {stderr}"
    );
}

#[test]
fn a_malformed_release_table_is_a_configuration_error() {
    let fixture = Fixture::new();
    for (label, table) in [
        (
            "an absolute path",
            "[[release.targets]]\npath = \"/etc/passwd\"\nkind = \"cargo-workspace-version\"\n",
        ),
        (
            "an escaping path",
            "[[release.targets]]\npath = \"../outside/Cargo.toml\"\nkind = \"cargo-workspace-version\"\n",
        ),
        (
            "a dependency target without keys",
            "[[release.targets]]\npath = \"Cargo.toml\"\nkind = \"cargo-dependency-version\"\n",
        ),
        (
            "a text target without a match",
            "[[release.targets]]\npath = \"README.md\"\nkind = \"text-version\"\n",
        ),
        (
            "a keys field the kind ignores",
            "[[release.targets]]\npath = \"Cargo.toml\"\nkind = \"cargo-workspace-version\"\nkeys = [\"x-*\"]\n",
        ),
        (
            "an empty declared command",
            "[release.lockfile]\ncommand = []\n",
        ),
    ] {
        fixture.write("do-harness.toml", &format!("schema-version = 1\n\n{table}"));
        let (code, _, stderr) = fixture.prepare(&[NEXT]);
        assert_eq!(
            code,
            Some(2),
            "{label} is a configuration error (usage exit)"
        );
        assert!(
            stderr.contains("[release]"),
            "{label}: the refusal must name the table: {stderr}"
        );
    }
}

#[cfg(unix)]
#[test]
fn prepare_preserves_the_file_mode() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let path = fixture.root.join("Cargo.toml");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    let (code, _, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(0), "prepare failed: {stderr}");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640, "a rewrite must not leave the manifest 0600");
}

#[cfg(unix)]
#[test]
fn the_reference_script_produces_the_same_tree() {
    let fixture = Fixture::new();
    let script_dir = fixture.root.parent().unwrap().join("script");
    fixture.copy_to(&script_dir);

    let (code, stdout, stderr) = fixture.prepare_skipping_steps(NEXT);
    assert_eq!(code, Some(0), "native prepare failed: {stderr}");
    let (code, script_stdout, script_stderr) = Fixture::script_prepare(&script_dir, NEXT);
    assert_eq!(code, Some(0), "reference prepare failed: {script_stderr}");
    assert_eq!(stdout, script_stdout, "the summaries must agree");

    for file in fixture.files() {
        let native = std::fs::read_to_string(fixture.root.join(&file)).unwrap();
        let script = std::fs::read_to_string(script_dir.join(&file)).unwrap();
        assert_eq!(native, script, "{file} differs from the reference");
    }
}
