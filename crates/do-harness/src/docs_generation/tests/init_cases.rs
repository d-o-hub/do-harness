//! `do-harness docs init`: the bootstrap path for an adopting repository.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::docs_generation::contract::build;
use crate::docs_generation::init::{
    CONTRACTS_FILE, InitError, bootstrap, contracts_policy, summary,
};
use crate::docs_generation::sync;
use crate::docs_generation::tests::support::sample_contract;

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    fs::write(path, content).expect("file");
}

fn read(root: &Path, relative: &str) -> String {
    fs::read_to_string(root.join(relative)).expect("read file")
}

#[test]
fn an_empty_repository_gets_a_synced_documentation_contract() {
    let contract = build();
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "README.md", "# Widget\n\nExisting prose.\n");

    let (created, report) = bootstrap(dir.path(), &contract, false).expect("bootstrap");
    assert!(report.is_clean(), "{}", report.message());
    assert_eq!(report.checked, sync::expectations(&contract).len());
    for path in [
        sync::CLI_REFERENCE_FILE,
        sync::CONTRACT_FILE,
        CONTRACTS_FILE,
    ] {
        assert!(created.written.iter().any(|item| item == path), "{path}");
        assert!(dir.path().join(path).is_file(), "{path} exists");
    }
    assert_eq!(
        created.written,
        [
            sync::CLI_REFERENCE_FILE.to_string(),
            format!("{} (region `{}`)", sync::README_FILE, sync::README_REGION),
            sync::CONTRACT_FILE.to_string(),
            CONTRACTS_FILE.to_string(),
        ]
    );

    let reference = read(dir.path(), sync::CLI_REFERENCE_FILE);
    for command in &contract.commands {
        let region = format!("{}{}", sync::COMMAND_REGION_PREFIX, command.path);
        assert!(
            reference.contains(&format!("<!-- BEGIN GENERATED: {region} -->")),
            "the skeleton carries a marker pair per command path: {region}"
        );
    }
    assert!(reference.contains("<!-- BEGIN GENERATED: cli-globals -->"));
}

#[test]
fn the_readme_region_is_appended_and_the_prose_is_untouched() {
    let contract = build();
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "README.md", "# Widget\n\nExisting prose.\n");

    bootstrap(dir.path(), &contract, false).expect("bootstrap");
    let readme = read(dir.path(), sync::README_FILE);
    assert!(
        readme.starts_with("# Widget\n\nExisting prose.\n"),
        "{readme}"
    );
    assert!(readme.contains("## Command reference"), "{readme}");
    assert!(readme.contains(&format!(
        "<!-- BEGIN GENERATED: {} -->",
        sync::README_REGION
    )));
    assert!(sync::check_contract(dir.path(), &contract).is_clean());
}

#[test]
fn a_second_run_creates_nothing_and_reports_what_it_kept() {
    let contract = build();
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "README.md", "# Widget\n");
    bootstrap(dir.path(), &contract, false).expect("first bootstrap");

    let (created, report) = bootstrap(dir.path(), &contract, false).expect("second bootstrap");
    assert!(created.written.is_empty(), "{created:?}");
    assert_eq!(created.kept.len(), 4, "{created:?}");
    assert!(report.is_clean());
    let text = summary(&created, &report);
    assert!(
        text.contains("every documentation artifact was already present"),
        "{text}"
    );
    assert!(text.contains("kept"), "{text}");
}

#[test]
fn an_existing_reference_is_never_rewritten() {
    let contract = sample_contract();
    let dir = tempfile::tempdir().expect("tempdir");
    write(
        dir.path(),
        sync::CLI_REFERENCE_FILE,
        "# Our own reference\n\nHand-written prose stays.\n",
    );
    write(dir.path(), "README.md", "# Widget\n");

    let (created, report) = bootstrap(dir.path(), &contract, false).expect("bootstrap");
    assert_eq!(
        read(dir.path(), sync::CLI_REFERENCE_FILE),
        "# Our own reference\n\nHand-written prose stays.\n"
    );
    assert!(
        created
            .kept
            .iter()
            .any(|item| item == sync::CLI_REFERENCE_FILE),
        "{created:?}"
    );
    assert!(!report.is_clean(), "the missing regions are named");
    assert!(
        report.message().contains(&format!(
            "{}: region `{}",
            sync::CLI_REFERENCE_FILE,
            sync::COMMAND_REGION_PREFIX
        )),
        "{}",
        report.message()
    );
}

#[test]
fn writing_is_refused_while_ci_is_set() {
    let contract = build();
    let dir = tempfile::tempdir().expect("tempdir");
    let error = bootstrap(dir.path(), &contract, true).expect_err("refused");
    assert!(matches!(error, InitError::Usage(_)));
    assert!(!dir.path().join(sync::CLI_REFERENCE_FILE).exists());
}

#[test]
fn a_contract_without_commands_writes_nothing() {
    let mut contract = sample_contract();
    contract.commands.clear();
    let dir = tempfile::tempdir().expect("tempdir");
    let error = bootstrap(dir.path(), &contract, false).expect_err("refused");
    assert!(matches!(error, InitError::Usage(_)));
    assert!(!dir.path().join(sync::CLI_REFERENCE_FILE).exists());
}

#[test]
fn the_starter_policy_classifies_tracked_markdown_by_convention() {
    let dir = tempfile::tempdir().expect("tempdir");
    for path in [
        "README.md",
        "docs/adoption.md",
        "docs/releases/v0.1.0.md",
        "tests/fixtures/README.md",
        "vendor/dep/README.md",
    ] {
        write(dir.path(), path, "# doc\n");
    }
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("git");
        assert!(output.status.success(), "{args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);

    let policy = contracts_policy(dir.path());
    assert!(policy.starts_with("version = 1"), "{policy}");
    for expected in [
        "path = \"README.md\"\nclassification = \"maintained\"",
        "glob = \"docs/*.md\"\nclassification = \"maintained\"",
        "glob = \"docs/releases/*.md\"\nclassification = \"historical\"",
        "glob = \"tests/fixtures/*.md\"\nclassification = \"fixture\"",
        "glob = \"vendor/dep/*.md\"\nclassification = \"vendored\"",
    ] {
        assert!(
            policy.contains(expected),
            "missing {expected} in:\n{policy}"
        );
    }
    assert!(policy.contains("reason = "), "{policy}");
}

#[test]
fn a_repository_without_tracked_markdown_gets_an_empty_policy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let policy = contracts_policy(dir.path());
    assert!(policy.contains("declares none"), "{policy}");
    assert!(!policy.contains("\n[[rules]]\n"), "{policy}");
}

/// The shipped command refuses to write under `CI`, so the bootstrap itself is
/// driven through the same function with the flag off: a test that called `run`
/// passed locally and failed on every CI run, where `CI` is set.
#[test]
fn the_bootstrap_reaches_a_synced_contract_with_the_real_cli() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "README.md", "# Widget\n");
    let (created, report) = bootstrap(dir.path(), &build(), false).expect("bootstrap");
    assert!(!created.written.is_empty(), "{created:?}");
    assert!(dir.path().join(sync::CLI_REFERENCE_FILE).is_file());
    assert!(dir.path().join(sync::CONTRACT_FILE).is_file());
    assert!(dir.path().join(CONTRACTS_FILE).is_file());
    assert!(report.is_clean(), "{}", report.message());
}
