//! Proofs for the native example gate: the marker grammar, the fence scanner,
//! the manifest's contract, and both directions of a fixture run.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

/// A shell with deterministic exit codes, resolved the way the command resolves
/// a binary — so the fixture runner is exercised without depending on a process
/// identity API or on this test binary's own argument parser.
///
/// Windows needs the executable suffix: `PATH` holds `cmd.exe`, so probing for
/// `cmd` finds nothing and every test using this helper would panic. `ComSpec`
/// is the environment variable Windows documents for the command interpreter,
/// so it is tried first there.
fn shell() -> (std::path::PathBuf, &'static str) {
    let (stem, flag) = if cfg!(windows) {
        ("cmd", "/c")
    } else {
        ("sh", "-c")
    };
    if cfg!(windows) {
        if let Some(comspec) = std::env::var_os("ComSpec") {
            let path = std::path::PathBuf::from(comspec);
            if path.is_file() {
                return (path, flag);
            }
        }
    }
    let names = [
        format!("{stem}{}", std::env::consts::EXE_SUFFIX),
        stem.to_owned(),
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    for name in names.iter().filter(|name| !name.is_empty()) {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return (candidate, flag);
            }
        }
    }
    panic!("cannot find a shell on PATH");
}

use super::blocks;
use super::command::{resolve_binary_from, resolve_binary_with};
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
    let (binary, flag) = shell();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let fixture = Fixture {
        setup_steps: Vec::new(),
        displayed_command: String::new(),
        commands: vec![super::manifest::CommandSpec {
            // A shell that exits 7 proves the command reached the binary and the
            // comparison caught the mismatch, without relying on any process
            // identity API or on this test binary's argument parser.
            argv: vec![flag.to_owned(), "exit 7".to_owned()],
            expected_exit: 0,
        }],
        file_assertions: std::collections::BTreeMap::new(),
        platforms: None,
        kind: None,
    };
    let error = run::run_fixture(&binary, &fixture, &work, &home).unwrap_err();
    assert!(error.contains("returned exit code 7"), "{error}");
}

#[test]
fn a_command_expecting_a_usage_error_passes_and_a_wrong_expectation_fails() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let (binary, flag) = shell();
    let expect = |code: i32| Fixture {
        setup_steps: Vec::new(),
        displayed_command: String::new(),
        commands: vec![super::manifest::CommandSpec {
            // `--list` is libtest's listing mode: deterministic exit 0, so the
            // comparison is proved in both directions without depending on
            // clap's own exit codes from inside the harness.
            argv: vec![flag.to_owned(), "exit 0".to_owned()],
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
    let (binary, _) = shell();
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
    run::run_fixture(&binary, &no_commands, &work, &home).unwrap();
    std::fs::remove_file(work.join("do-harness.toml")).unwrap();
    let error = run::run_fixture(&binary, &no_commands, &work, &home).unwrap_err();
    assert!(error.contains("Expected file 'do-harness.toml'"), "{error}");
}

// ---------- binary resolution ----------

#[test]
fn a_workspace_relative_bin_is_anchored_at_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    let relative = Path::new("target").join("release").join("do-harness");
    let bin = dir.path().join(&relative);
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    std::fs::write(&bin, b"#!/bin/sh\n").unwrap();

    let resolved = resolve_binary_with(dir.path(), Some(relative.clone())).unwrap();

    assert!(
        resolved.is_absolute(),
        "a fixture runs in a temporary directory, so the resolved path must be absolute: {}",
        resolved.display()
    );
    assert_eq!(resolved, bin);
}

/// A workspace build outranks an installed copy on `PATH`: the installed binary
/// may be an earlier release, and comparing this workspace's version against it
/// is how `docs examples` failed on a correct tree (#795).
#[test]
fn the_workspace_build_outranks_a_binary_on_path() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let name = if cfg!(windows) {
        "do-harness.exe"
    } else {
        "do-harness"
    };
    let workspace = root.join("target/release").join(name);
    std::fs::create_dir_all(workspace.parent().unwrap()).unwrap();
    std::fs::write(&workspace, b"#!/bin/sh\n").unwrap();
    let installed_dir = root.join("installed");
    std::fs::create_dir_all(&installed_dir).unwrap();
    let installed = installed_dir.join(name);
    std::fs::write(&installed, b"#!/bin/sh\n").unwrap();

    let resolved = resolve_binary_from(root, None, Some(installed_dir.into_os_string())).unwrap();
    assert_eq!(
        resolved, workspace,
        "the workspace build must win over an installed copy"
    );
}

/// Without a workspace build the installed copy is still the answer, so an
/// adopter who installed the CLI and vendored no sources keeps working.
#[test]
fn a_binary_on_path_is_used_when_the_workspace_has_no_build() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let name = if cfg!(windows) {
        "do-harness.exe"
    } else {
        "do-harness"
    };
    let installed_dir = root.join("installed");
    std::fs::create_dir_all(&installed_dir).unwrap();
    let installed = installed_dir.join(name);
    std::fs::write(&installed, b"#!/bin/sh\n").unwrap();

    let resolved = resolve_binary_from(root, None, Some(installed_dir.into_os_string())).unwrap();
    assert_eq!(resolved, installed);
}

#[test]
fn an_absolute_bin_is_used_verbatim() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("do-harness");
    std::fs::write(&bin, b"#!/bin/sh\n").unwrap();

    let resolved = resolve_binary_with(dir.path(), Some(bin.clone())).unwrap();

    assert_eq!(resolved, bin);
}

#[test]
fn a_missing_relative_bin_names_both_the_value_and_the_resolved_path() {
    let dir = tempfile::tempdir().unwrap();
    let error = resolve_binary_with(
        dir.path(),
        Some(Path::new("target/release/do-harness").to_path_buf()),
    )
    .unwrap_err();

    // Destructure rather than `Debug`-format: `Debug` escapes the separators, so
    // on Windows the message holds `\\` and a `contains` against a real path
    // would fail for the wrong reason.
    let super::command::ExamplesError::Usage(message) = error else {
        panic!("a missing binary must report Usage, got {error:?}");
    };
    assert!(message.contains("target/release/do-harness"), "{message}");
    assert!(
        message.contains(&dir.path().display().to_string()),
        "the diagnostic must show where the relative value resolved to: {message}"
    );
}
