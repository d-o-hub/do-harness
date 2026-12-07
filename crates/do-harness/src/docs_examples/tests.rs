//! Proofs for the native example gate: the marker grammar, the fence scanner,
//! the manifest's contract, and both directions of a fixture run.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

/// This test binary, located the way the command locates itself.
fn binary_under_test() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::args_os().next().unwrap())
}

use super::blocks;
use super::manifest::{Fixture, Manifest};
use super::marker::{self, Classification};
use super::run;

// ---------- marker ----------

#[test]
fn a_marker_parses_with_and_without_the_id_prefix() {
    let plain =
        marker::parse("<!-- example: demo classification=illustrative reason=\"shape\" -->")
            .unwrap()
            .unwrap();
    assert_eq!(plain.id, "demo");
    assert_eq!(plain.classification, Classification::Illustrative);
    assert_eq!(plain.fixture, "demo");

    let prefixed =
        marker::parse("<!-- example: id=demo classification=historical reason='old' -->")
            .unwrap()
            .unwrap();
    assert_eq!(prefixed.id, "demo");
    assert_eq!(prefixed.classification, Classification::Historical);
}

#[test]
fn a_fixture_override_is_honoured_and_the_keyword_is_case_insensitive() {
    let found = marker::parse("<!-- EXAMPLE: demo classification=executable fixture=other -->")
        .unwrap()
        .unwrap();
    assert_eq!(found.fixture, "other");
}

#[test]
fn a_non_executable_marker_must_state_a_reason() {
    let error = marker::parse("<!-- example: demo classification=illustrative -->")
        .unwrap()
        .unwrap_err();
    assert!(error.contains("must specify a non-empty reason"), "{error}");
}

#[test]
fn an_unknown_classification_is_refused() {
    let error = marker::parse("<!-- example: demo classification=maybe reason=\"x\" -->")
        .unwrap()
        .unwrap_err();
    assert!(error.contains("Invalid classification"), "{error}");
}

#[test]
fn an_ordinary_comment_is_not_a_marker() {
    assert!(marker::parse("<!-- a note -->").is_none());
    assert!(marker::parse("plain text").is_none());
}

// ---------- blocks ----------

#[test]
fn a_marker_binds_to_the_fence_below_it() {
    let (found, errors) = blocks::extract(
        "docs/a.md",
        "text\n<!-- example: demo classification=executable -->\n```bash\ndo-harness verify\n```\n",
    );
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 3);
    assert_eq!(found[0].lang, "bash");
    assert_eq!(found[0].code, "do-harness verify");
}

#[test]
fn prose_between_a_marker_and_its_fence_cancels_the_binding() {
    let (found, errors) = blocks::extract(
        "docs/a.md",
        "<!-- example: demo classification=illustrative reason=\"shape\" -->\n\nprose\n\n```bash\ndo-harness verify\n```\n",
    );
    assert_eq!(found.len(), 0);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("Unclassified CLI/config example"),
        "{errors:?}"
    );
}

#[test]
fn a_marked_fence_is_never_unclassified_and_a_rust_fence_needs_no_marker() {
    let (found, errors) = blocks::extract(
        "docs/a.md",
        "<!-- example: demo classification=illustrative reason=\"shape\" -->\n```bash\ndo-harness verify\n```\n\n```rust\nfn main() {}\n```\n",
    );
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(found.len(), 1);
}

#[test]
fn a_config_fence_without_a_marker_is_reported() {
    let (_, errors) = blocks::extract(
        "docs/a.md",
        "```toml\n[[sensors]]\nname = \"x\"\n```\n\n```json\n{\"ok\": true}\n```\n",
    );
    assert_eq!(errors.len(), 2, "{errors:?}");
}

// ---------- manifest ----------

const MANIFEST: &str = r#"
version = 1

[fixtures.generic]
setup_steps = ["git_init"]
displayed_command = "do-harness init"
commands = [{ argv = ["init"], expected_exit = 0 }]

[fixtures.generic.file_assertions]
"do-harness.toml" = { exists = true, contains = 'language = "generic"' }

[fixtures.linux_only]
platforms = ["linux"]
commands = []
"#;

fn manifest_file(root: &Path) -> std::path::PathBuf {
    let path = root.join("manifest.toml");
    std::fs::write(&path, MANIFEST).unwrap();
    path
}

#[test]
fn the_manifest_loads_fixtures_and_their_assertions() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = Manifest::load(&manifest_file(dir.path())).unwrap();
    let fixture = manifest.fixtures.get("generic").unwrap();
    assert_eq!(fixture.setup_steps, vec!["git_init".to_owned()]);
    assert_eq!(fixture.commands[0].expected_exit, 0);
    let assertion = fixture.file_assertions.get("do-harness.toml").unwrap();
    assert!(assertion.exists);
    assert!(assertion.contains.is_some());
}

#[test]
fn an_unknown_platform_is_refused_and_a_declared_scope_skips_other_hosts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("manifest.toml");
    std::fs::write(
        &path,
        "version = 1\n[fixtures.x]\nplatforms = [\"plan9\"]\n",
    )
    .unwrap();
    let error = Manifest::load(&path).unwrap_err();
    assert!(error.0.contains("unknown platform"), "{}", error.0);

    let manifest = Manifest::load(&manifest_file(dir.path())).unwrap();
    let linux_only = manifest.fixtures.get("linux_only").unwrap();
    assert_eq!(
        Manifest::skips_this_host(linux_only),
        super::manifest::host_platform() != "linux"
    );
}

#[test]
fn a_wrong_manifest_version_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("manifest.toml");
    std::fs::write(&path, "version = 2\n").unwrap();
    let error = Manifest::load(&path).unwrap_err();
    assert!(error.0.contains("Unsupported fixture manifest version"));
}

// ---------- run ----------

#[test]
fn a_fixture_command_runs_against_the_binary_under_test() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let fixture = Fixture {
        setup_steps: Vec::new(),
        displayed_command: String::new(),
        commands: vec![super::manifest::CommandSpec {
            // This test binary rejects an unknown flag with libtest's own
            // "Unrecognized option" exit, so the run reaches the assertion with
            // a non-zero status instead of silently matching 0.
            argv: vec!["--definitely-not-a-flag".to_owned()],
            expected_exit: 0,
        }],
        file_assertions: std::collections::BTreeMap::new(),
        platforms: None,
        kind: None,
    };
    let binary = binary_under_test();
    let error = run::run_fixture(&binary, &fixture, &work, &home).unwrap_err();
    assert!(error.contains("returned exit code"), "{error}");
    assert!(
        error.contains("Unrecognized option"),
        "the binary under test is the one that ran: {error}"
    );
}

#[test]
fn a_command_expecting_a_usage_error_passes_and_a_wrong_expectation_fails() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let binary = binary_under_test();
    let expect = |code: i32| Fixture {
        setup_steps: Vec::new(),
        displayed_command: String::new(),
        commands: vec![super::manifest::CommandSpec {
            // `--list` is libtest's listing mode: deterministic exit 0, so the
            // comparison is proved in both directions without depending on
            // clap's own exit codes from inside the harness.
            argv: vec!["--list".to_owned()],
            expected_exit: code,
        }],
        file_assertions: std::collections::BTreeMap::new(),
        platforms: None,
        kind: None,
    };
    run::run_fixture(&binary, &expect(0), &work, &home).unwrap();
    let error = run::run_fixture(&binary, &expect(3), &work, &home).unwrap_err();
    assert!(error.contains("expected 3"), "{error}");
}

#[test]
fn a_missing_file_assertion_fails_and_a_present_one_passes() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = Manifest::load(&manifest_file(dir.path())).unwrap();
    let fixture = manifest.fixtures.get("generic").unwrap();
    let work = dir.path().join("work");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        work.join("do-harness.toml"),
        "language = \"generic\"\n[[sensors]]\n",
    )
    .unwrap();
    let mut no_commands = fixture.clone();
    no_commands.commands.clear();
    no_commands.setup_steps.clear();
    run::run_fixture(binary_under_test().as_path(), &no_commands, &work, &home).unwrap();
    std::fs::remove_file(work.join("do-harness.toml")).unwrap();
    let error =
        run::run_fixture(binary_under_test().as_path(), &no_commands, &work, &home).unwrap_err();
    assert!(error.contains("Expected file 'do-harness.toml'"), "{error}");
}
