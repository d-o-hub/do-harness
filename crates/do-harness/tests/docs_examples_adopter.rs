//! The native example gate proven end to end in a separate adopter.
//!
//! `docs_examples/tests.rs` proves the marker grammar, the manifest contract and
//! the parts of a run in isolation, and `ci_parity.rs` proves the missing-python
//! wrapper. Neither drives `do-harness docs examples` over a whole adopter
//! repository, so this fixture builds a disposable Git repository with no
//! copied `scripts/` and runs the real binary against it: the proof that #684's
//! port is usable outside this checkout.
//!
//! No shell is involved. `README.md` displays `do-harness --version`, whose
//! fixture runs `--version` directly, and the CLI prints its command name on
//! that line, so the displayed text is stale exactly when the parser's command
//! name changes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

mod support;

use support::{git, harness, run};

/// The absolute path of the binary under test, which is what an adopter's
/// `DO_HARNESS_BIN` would name.
fn test_cli() -> PathBuf {
    let raw = PathBuf::from(env!("CARGO_BIN_EXE_do-harness"));
    if raw.is_absolute() {
        return raw;
    }
    std::env::current_dir()
        .expect("a working directory")
        .join(raw)
}

/// One adopter repository: a classified README, a manifest and nothing else.
fn adopter() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch adopter");
    let root = dir.path();
    git(root, &["init", "-q"]);
    write(
        root,
        "README.md",
        "# Adopter\n\nRun the installed tool:\n\n\
         <!-- example: version classification=executable -->\n\
         ```shell\ndo-harness --version\n```\n",
    );
    write(
        root,
        "docs/contracts.toml",
        "version = 1\n\n\
         [[rules]]\npath = \"README.md\"\nclassification = \"maintained\"\n\
         reason = \"The adopter's only document.\"\n",
    );
    write(
        root,
        "tests/fixtures/docs-examples/manifest.toml",
        "version = 1\n\n\
         [fixtures.version]\n\
         displayed_command = \"do-harness --version\"\n\
         commands = [{ argv = [\"--version\"], expected_exit = 0 }]\n",
    );
    // A generic workspace resolves the explicit test root without guessing a
    // language pack.
    write(root, "do-harness.toml", "language = \"generic\"\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "adopter"]);
    dir
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create the fixture parent");
    }
    std::fs::write(&path, content).expect("write the fixture file");
}

/// Runs `docs examples` in `root` and returns its exit code, stdout and stderr.
fn examples(root: &Path) -> (Option<i32>, String, String) {
    let mut command = harness(root);
    command
        .arg("docs")
        .arg("examples")
        .env("DO_HARNESS_BIN", test_cli())
        .env("CI", "false");
    run(&mut command)
}

fn assert_clean(root: &Path, blocks: usize) {
    let (code, stdout, stderr) = examples(root);
    assert_eq!(code, Some(0), "stdout={stdout}\nstderr={stderr}");
    assert!(
        stdout.contains("Examples check OK")
            && stdout.contains(&format!("{blocks} classified block")),
        "the gate must report the blocks it verified: {stdout}"
    );
}

#[test]
fn a_classified_example_runs_in_a_separate_adopter() {
    let adopter = adopter();
    assert_clean(adopter.path(), 1);
}

#[test]
fn a_stale_displayed_command_names_the_document_and_the_example() {
    let adopter = adopter();
    let root = adopter.path();
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    write(
        root,
        "README.md",
        &readme.replace("do-harness --version", "do-harness obsolete"),
    );
    let (code, stdout, stderr) = examples(root);
    assert_eq!(code, Some(1), "stdout={stdout}\nstderr={stderr}");
    let output = format!("{stdout}{stderr}");
    for needle in [
        "README.md:6",
        "Stale displayed command",
        "version",
        "Expected: do-harness --version",
        "Found:    do-harness obsolete",
    ] {
        assert!(output.contains(needle), "missing {needle:?} in {output}");
    }
}

#[test]
fn an_unmarked_command_fence_is_a_finding() {
    let adopter = adopter();
    let root = adopter.path();
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    write(
        root,
        "README.md",
        &readme.replace("<!-- example: version classification=executable -->\n", ""),
    );
    let (code, stdout, stderr) = examples(root);
    assert_eq!(code, Some(1), "stdout={stdout}\nstderr={stderr}");
    assert!(
        format!("{stdout}{stderr}").contains("README.md"),
        "the finding must name the document: {stdout}{stderr}"
    );
}

#[test]
fn an_unknown_fixture_is_a_finding() {
    let adopter = adopter();
    let root = adopter.path();
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    write(
        root,
        "README.md",
        &readme.replace(
            "<!-- example: version classification=executable -->",
            "<!-- example: missing classification=executable -->",
        ),
    );
    let (code, stdout, stderr) = examples(root);
    assert_eq!(code, Some(1), "stdout={stdout}\nstderr={stderr}");
    assert!(
        format!("{stdout}{stderr}").contains("unknown fixture 'missing'"),
        "{stdout}{stderr}"
    );
}

#[test]
fn an_illustrative_example_is_not_executed() {
    let adopter = adopter();
    let root = adopter.path();
    write(
        root,
        "README.md",
        "# Adopter\n\n\
         <!-- example: shape classification=illustrative reason=\"shape only\" -->\n\
         ```shell\ndo-harness --version\n```\n\n\
         <!-- example: version classification=executable -->\n\
         ```shell\ndo-harness --version\n```\n",
    );
    assert_clean(root, 2);
}

#[test]
fn a_parser_check_only_example_with_bad_syntax_is_a_finding() {
    let adopter = adopter();
    let root = adopter.path();
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    write(
        root,
        "README.md",
        &format!(
            "{readme}\n\
             <!-- example: config classification=parser-check-only reason=\"shape\" -->\n\
             ```toml\nbroken = \n```\n"
        ),
    );
    let (code, stdout, stderr) = examples(root);
    assert_eq!(code, Some(1), "stdout={stdout}\nstderr={stderr}");
    assert!(
        format!("{stdout}{stderr}").contains("Invalid syntax in parser-check-only block 'config'"),
        "{stdout}{stderr}"
    );
}
