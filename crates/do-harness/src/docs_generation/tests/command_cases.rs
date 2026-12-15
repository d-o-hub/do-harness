//! `do-harness docs sync` end to end: the shipped gate, its exit classes, and
//! its refusals.
//!
//! Every case goes through [`command::run_contract`], the exact function the
//! subcommand calls, so a green suite here is evidence about the command rather
//! than about a copy of its logic.

use std::fs;
use std::path::Path;

use crate::docs_generation::command::{self, Mode, SyncError};
use crate::docs_generation::contract;
use crate::docs_generation::sync;
use crate::docs_generation::tests::support::{fixture_repo, sample_contract};

/// The violation text, or a panic naming what came back instead.
fn violation(result: Result<String, SyncError>) -> String {
    match result {
        Err(SyncError::Violation(message)) => message,
        Ok(message) => panic!("expected a violation, got a pass: {message}"),
        Err(SyncError::Usage(message)) => panic!("expected a violation, got usage: {message}"),
    }
}

/// The usage text, or a panic naming what came back instead.
fn usage(result: Result<String, SyncError>) -> String {
    match result {
        Err(SyncError::Usage(message)) => message,
        Ok(message) => panic!("expected a usage error, got a pass: {message}"),
        Err(SyncError::Violation(message)) => panic!("expected a usage error, got {message}"),
    }
}

/// Drops the first command row of the generated `README.md` index.
fn drop_readme_row(root: &Path) {
    let readme = root.join(sync::README_FILE);
    let text = fs::read_to_string(&readme).expect("fixture README");
    let lines: Vec<&str> = text.lines().collect();
    let separator = lines
        .iter()
        .position(|line| line.starts_with("| ---"))
        .expect("table separator row");
    let dropped = lines
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != separator + 1)
        .map(|(_, line)| *line)
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&readme, format!("{dropped}\n")).expect("mutated README");
}

#[test]
fn a_synced_checkout_passes_and_names_how_many_blocks_it_compared() {
    let contract = contract::build();
    let dir = fixture_repo(&contract);
    let message =
        command::run_contract(dir.path(), &contract, Mode::Check, false).expect("clean fixture");
    let expected = sync::expectations(&contract).len();
    assert!(
        message.contains("is in sync"),
        "pass message names the verdict: {message}"
    );
    assert!(
        message.contains(&format!("{expected} generated blocks verified")),
        "pass message names the block count ({expected}): {message}"
    );
}

#[test]
fn a_single_drifting_row_is_a_violation_that_names_the_repair() {
    let contract = contract::build();
    let dir = fixture_repo(&contract);
    drop_readme_row(dir.path());
    let readme = dir.path().join(sync::README_FILE);
    let drifted = fs::read(&readme).expect("drifted README");

    let message = violation(command::run_contract(
        dir.path(),
        &contract,
        Mode::Check,
        false,
    ));
    assert!(
        message.contains(sync::README_REGION),
        "the report names the region: {message}"
    );
    assert!(
        message.contains(&format!("repair: {}", sync::REPAIR_COMMAND)),
        "the report names the native repair command: {message}"
    );
    assert_eq!(
        drifted,
        fs::read(&readme).expect("README after check"),
        "check mode never writes"
    );
}

#[test]
fn write_repairs_the_diff_and_reverifies_the_whole_set() {
    let contract = contract::build();
    let dir = fixture_repo(&contract);
    drop_readme_row(dir.path());

    let message =
        command::run_contract(dir.path(), &contract, Mode::Write, false).expect("repairable");
    assert!(
        message.starts_with("updated 1 generated block:"),
        "the report counts what it rewrote: {message}"
    );
    assert!(
        message.contains(sync::README_REGION),
        "the report names the rewritten region: {message}"
    );
    let clean =
        command::run_contract(dir.path(), &contract, Mode::Check, false).expect("repair verified");
    assert!(clean.contains("is in sync"), "{clean}");
}

#[test]
fn a_second_write_reports_already_in_sync_and_leaves_bytes_alone() {
    let contract = contract::build();
    let dir = fixture_repo(&contract);
    let before = fs::read(dir.path().join(sync::README_FILE)).expect("README");
    let message =
        command::run_contract(dir.path(), &contract, Mode::Write, false).expect("nothing to do");
    assert!(
        message.contains("already in sync"),
        "a no-op write is named as such: {message}"
    );
    assert_eq!(
        before,
        fs::read(dir.path().join(sync::README_FILE)).expect("README")
    );
}

#[test]
fn write_is_refused_while_ci_is_set_and_touches_nothing() {
    let contract = contract::build();
    let dir = fixture_repo(&contract);
    drop_readme_row(dir.path());
    let readme = dir.path().join(sync::README_FILE);
    let drifted = fs::read(&readme).expect("drifted README");

    let message = usage(command::run_contract(
        dir.path(),
        &contract,
        Mode::Write,
        true,
    ));
    assert!(
        message.contains("refusing to write"),
        "the refusal says why: {message}"
    );
    assert_eq!(
        drifted,
        fs::read(&readme).expect("README after refusal"),
        "a refused write leaves the artifact untouched"
    );
}

#[test]
fn a_missing_marker_pair_is_not_repaired_by_write() {
    let contract = contract::build();
    let dir = fixture_repo(&contract);
    let reference = dir.path().join(sync::CLI_REFERENCE_FILE);
    let text = fs::read_to_string(&reference).expect("fixture reference");
    let id = sync::expectations(&contract)
        .into_iter()
        .filter_map(|expectation| expectation.region)
        .find(|region| region.starts_with(sync::COMMAND_REGION_PREFIX))
        .expect("a command region exists");
    let begin = format!("<!-- BEGIN GENERATED: {id} -->");
    let end = format!("<!-- END GENERATED: {id} -->");
    let start = text.find(&begin).expect("begin marker");
    let stop = text.find(&end).expect("end marker") + end.len();
    fs::write(&reference, format!("{}{}", &text[..start], &text[stop..])).expect("removed region");

    let message = violation(command::run_contract(
        dir.path(),
        &contract,
        Mode::Write,
        false,
    ));
    assert!(
        message.contains(&id),
        "the report names the missing region: {message}"
    );
    assert!(
        message.contains("marker pair"),
        "the report says the marker pair is manual: {message}"
    );
}

#[test]
fn write_creates_a_missing_contract_fixture_from_the_cli_definitions() {
    let contract = sample_contract();
    let dir = fixture_repo(&contract);
    let fixture = dir.path().join(sync::CONTRACT_FILE);
    fs::remove_dir_all(fixture.parent().expect("fixture parent")).expect("removed fixture dir");

    let message = violation(command::run_contract(
        dir.path(),
        &contract,
        Mode::Check,
        false,
    ));
    assert!(
        message.contains("missing generated file"),
        "the report names the class: {message}"
    );
    assert!(
        !message.contains("marker pair"),
        "a whole-file artifact has no marker pair to add: {message}"
    );

    let written = command::run_contract(dir.path(), &contract, Mode::Write, false)
        .expect("a missing generated file is written");
    assert!(
        written.contains(sync::CONTRACT_FILE),
        "the write names what it created: {written}"
    );
    assert!(fixture.exists(), "the fixture now exists");
    command::run_contract(dir.path(), &contract, Mode::Check, false)
        .expect("the checkout is in sync once the fixture is written");
}

#[test]
fn a_contract_without_commands_is_a_failed_gate_in_both_modes() {
    let mut contract = sample_contract();
    contract.commands.clear();
    let dir = fixture_repo(&contract);
    let before = fs::read_to_string(dir.path().join(sync::README_FILE)).expect("README");

    let message = violation(command::run_contract(
        dir.path(),
        &contract,
        Mode::Check,
        false,
    ));
    assert!(
        message.contains("no command paths"),
        "the vacuous run is named, not passed: {message}"
    );
    violation(command::run_contract(
        dir.path(),
        &contract,
        Mode::Write,
        false,
    ));
    assert_eq!(
        before,
        fs::read_to_string(dir.path().join(sync::README_FILE)).expect("README"),
        "a vacuous run rewrites nothing"
    );
}

#[test]
fn an_unreadable_artifact_is_a_violation_not_a_crash() {
    let contract = sample_contract();
    let dir = fixture_repo(&contract);
    fs::remove_file(dir.path().join(sync::CONTRACT_FILE)).expect("removed contract file");
    let message = violation(command::run_contract(
        dir.path(),
        &contract,
        Mode::Check,
        false,
    ));
    assert!(
        message.contains(sync::CONTRACT_FILE),
        "the report names the unreadable file: {message}"
    );
}
