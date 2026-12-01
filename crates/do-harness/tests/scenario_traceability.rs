//! Real CLI coverage for explicitly mapped verification scenarios.
//!
//! The runner is this test binary: a `#[ignore]`d child test drives the real
//! task-guard accept/reject contract and prints the versioned `COVERAGE:` line.
//! That keeps the fixture portable (no shell) and honest — the branch comes from
//! the guard's own outcome, never from "some test failed".

#![allow(clippy::unwrap_used)]

use serde_json::Value;
use std::path::{Path, PathBuf};

mod support;

use support::{git, harness, run};

fn toml_argv(argv: &[String]) -> String {
    // TOML literal strings: a Windows path contains backslashes, which a basic
    // string would interpret as escapes.
    argv.iter()
        .map(|arg| format!("'{arg}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

struct Sensor<'a> {
    name: &'a str,
    child: &'a str,
}

fn repo(sensors: &[Sensor<'_>], mapping: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::create_dir(root.join("plans")).unwrap();
    std::fs::write(
        root.join("plans/contract.md"),
        "# Reject invalid attempts\n",
    )
    .unwrap();
    std::fs::write(root.join("plans/verification-scenarios.json"), mapping).unwrap();
    let mut config = String::from("language = \"generic\"\n[signal-sets]\nverification = [");
    config.push_str(
        &sensors
            .iter()
            .map(|sensor| format!("\"{}\"", sensor.name))
            .collect::<Vec<_>>()
            .join(", "),
    );
    config.push_str("]\n");
    for sensor in sensors {
        let argv = toml_argv(&[
            // Re-invokes this same test binary as the fixture sensor: the path
            // identifies the running harness, not an untrusted input.
            // nosemgrep: rust.lang.security.current-exe.current-exe
            std::env::current_exe().unwrap().display().to_string(),
            "--exact".to_owned(),
            sensor.child.to_owned(),
            "--ignored".to_owned(),
            "--nocapture".to_owned(),
        ]);
        config.push_str("[[sensors]]\nname = \"");
        config.push_str(sensor.name);
        config.push_str("\"\nargv = [");
        config.push_str(&argv);
        config.push_str("]\nwhen-changed = [\"src/**/*.rs\"]\n");
    }
    std::fs::write(root.join("do-harness.toml"), config).unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "test: scenario contract"]);
    (dir, root)
}

fn binding(scenario: &str, sensor: &str, child: &str, branch: &str) -> String {
    format!(
        r#"{{"id":"{scenario}","expected":"{branch}","sensor":"{sensor}","test_id":"{child}"}}"#
    )
}

fn status(root: &Path, expected: i32) -> Value {
    let (code, out, err) =
        run(harness(root).args(["status", "--set", "verification", "--format", "json"]));
    assert_eq!(code, Some(expected), "exit {code:?}\n{out}\n{err}");
    serde_json::from_str(&out).unwrap()
}

fn run_verify(root: &Path, expected: i32) -> (String, String) {
    let (code, out, err) =
        run(harness(root).args(["verify", "--set", "verification", "--format", "json"]));
    assert_eq!(code, Some(expected), "exit {code:?}\n{out}\n{err}");
    (out, err)
}

#[test]
fn the_exact_executed_scenario_is_sealed_and_its_spec_is_a_freshness_input() {
    let mapping = format!(
        r#"{{"schema_version":1,"signal_set":"verification","enforce":true,
        "requirements":[{{"id":"guard.add","source":"plans/contract.md",
        "required_branches":["accept","reject"],"scenarios":[{},{}]}}]}}"#,
        binding(
            "guard.add.accept",
            "guard",
            "scenario_guard_accept",
            "accept"
        ),
        binding(
            "guard.add.reject",
            "guard_reject",
            "scenario_guard_reject",
            "reject"
        )
    );
    let (_dir, root) = repo(
        &[
            Sensor {
                name: "guard",
                child: "scenario_guard_accept",
            },
            Sensor {
                name: "guard_reject",
                child: "scenario_guard_reject",
            },
        ],
        &mapping,
    );
    run_verify(&root, 0);
    let report = status(&root, 0);
    let results = report["evidence"]["scenario_results"].as_array().unwrap();
    assert_eq!(results.len(), 2, "{report}");
    assert_eq!(results[0]["scenario"], "guard.add.accept");
    assert_eq!(results[0]["outcome"], "passed");
    assert_eq!(results[1]["scenario"], "guard.add.reject");
    assert_eq!(results[1]["outcome"], "passed");
    assert_eq!(report["state"], "green");

    // The specification file is a freshness input: editing it stales the
    // recorded outcome without any sensor result changing.
    std::fs::write(
        root.join("plans/contract.md"),
        "# Reject incompatible attempts\n",
    )
    .unwrap();
    assert_eq!(status(&root, 1)["state"], "stale");
    run_verify(&root, 0);
    assert_eq!(status(&root, 0)["state"], "green");
}

#[test]
fn a_passing_sensor_does_not_prove_a_test_that_never_ran() {
    // The sensor passes (the accept branch is real) but the scenario is bound to
    // an identity the runner never reports.
    let mapping = format!(
        r#"{{"schema_version":1,"signal_set":"verification","enforce":true,
        "requirements":[{{"id":"guard.add","source":"plans/contract.md",
        "scenarios":[{}]}}]}}"#,
        binding(
            "guard.add.missing",
            "guard",
            "scenario_guard_absent",
            "accept"
        )
    );
    let (_dir, root) = repo(
        &[Sensor {
            name: "guard",
            child: "scenario_guard_accept",
        }],
        &mapping,
    );
    let (out, err) = run_verify(&root, 1);
    assert!(
        err.contains("scenario check(s) failed: guard.add.missing"),
        "{out}\n{err}"
    );
    let report = status(&root, 1);
    assert_eq!(
        report["evidence"]["scenario_results"][0]["outcome"],
        "not_run"
    );
}

#[test]
fn an_unmapped_scenario_is_reported_and_never_passed() {
    let mapping = format!(
        r#"{{"schema_version":1,"signal_set":"verification","enforce":true,
        "requirements":[{{"id":"guard.add","source":"plans/contract.md",
        "scenarios":[{}]}}]}}"#,
        // Declared with no sensor and no test id: an inventoried gap.
        r#"{"id":"guard.add.unmapped","expected":"reject"}"#
    );
    let (_dir, root) = repo(
        &[Sensor {
            name: "guard",
            child: "scenario_guard_accept",
        }],
        &mapping,
    );
    let (out, err) = run_verify(&root, 1);
    assert!(
        err.contains("scenario check(s) failed: guard.add.unmapped"),
        "{out}\n{err}"
    );
    let report = status(&root, 1);
    let result = &report["evidence"]["scenario_results"][0];
    assert_eq!(result["outcome"], "unmapped");
    assert!(
        result.get("sensor").is_none() && result.get("test_id").is_none(),
        "an unmapped row carries no binding: {result}"
    );
    assert_eq!(report["reason"], "scenario_checks_failed", "{report}");
}

#[test]
fn a_malformed_trailing_marker_is_unknown_and_never_a_pass() {
    // The child prints a valid report and then a malformed one; only the final
    // marker counts, so the valid bytes cannot rescue the run.
    let mapping = format!(
        r#"{{"schema_version":1,"signal_set":"verification","enforce":true,
        "requirements":[{{"id":"guard.add","source":"plans/contract.md",
        "scenarios":[{}]}}]}}"#,
        binding(
            "guard.add.accept",
            "guard",
            "scenario_guard_malformed",
            "accept"
        )
    );
    let (_dir, root) = repo(
        &[Sensor {
            name: "guard",
            child: "scenario_guard_malformed",
        }],
        &mapping,
    );
    run_verify(&root, 1);
    let report = status(&root, 1);
    assert_eq!(
        report["evidence"]["scenario_results"][0]["outcome"],
        "unknown"
    );
}

#[test]
fn an_advisory_mapping_reports_rows_without_changing_the_verdict() {
    let mapping = format!(
        r#"{{"schema_version":1,"signal_set":"verification","enforce":false,
        "requirements":[{{"id":"guard.add","source":"plans/contract.md",
        "scenarios":[{}]}}]}}"#,
        binding(
            "guard.add.accept",
            "guard",
            "scenario_guard_absent",
            "accept"
        )
    );
    let (_dir, root) = repo(
        &[Sensor {
            name: "guard",
            child: "scenario_guard_accept",
        }],
        &mapping,
    );
    run_verify(&root, 0);
    let report = status(&root, 0);
    assert_eq!(
        report["evidence"]["scenario_results"][0]["outcome"],
        "not_run"
    );
    assert_eq!(report["state"], "green", "{report}");
}

/// Builds the small task-guard repository every child probe uses.
fn guard_repo(contract_version: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::create_dir(root.join("plans")).unwrap();
    std::fs::write(
        root.join("plans/methods.json"),
        r#"{"methods":[{"name":"pilot","preconditions":[],"subtasks":[
            {"name":"review","sensor":null,"spike_candidate":false}]}]}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("plans/task-guards.json"),
        r#"{"schema_version":1,"mode":"enforce","bindings":[{
            "method":"pilot","transition":"add",
            "all":[{"predicate":"config.contract_version","version":"0.2.0"}],
            "otherwise":"reject"}]}"#,
    )
    .unwrap();
    let mut config = String::from("language = \"generic\"\n");
    if let Some(version) = contract_version {
        config.push_str("contract_version = \"");
        config.push_str(version);
        config.push_str("\"\n");
    }
    std::fs::write(root.join("do-harness.toml"), config).unwrap();
    (dir, root)
}

/// The real task-guard contract: does an `add` guard accept this repository?
fn guard_accepts(contract_version: Option<&str>) -> bool {
    let (_dir, root) = guard_repo(contract_version);
    let (code, out, err) = run(harness(&root).args(["task", "add", "review", "--method", "pilot"]));
    match code {
        Some(0) => true,
        Some(2) => {
            assert!(
                err.contains("contract_version"),
                "a refused add must name the guard: {out}\n{err}"
            );
            false
        }
        other => panic!("unexpected exit {other:?}: {out}\n{err}"),
    }
}

fn emit(rows: &str) {
    println!("COVERAGE: {{\"scenario_schema_version\":1,\"tests\":[{rows}]}}");
}

#[test]
#[ignore = "runner child: invoked by the scenario fixture as the sensor process"]
fn scenario_guard_accept() {
    assert!(
        guard_accepts(Some("0.2.0")),
        "the accept branch requires a matching contract version"
    );
    emit(r#"{"id":"scenario_guard_accept","branch":"accept","outcome":"passed"}"#);
}

#[test]
#[ignore = "runner child: invoked by the scenario fixture as the sensor process"]
fn scenario_guard_reject() {
    assert!(
        !guard_accepts(Some("0.1.0")),
        "the reject branch requires a mismatched contract version"
    );
    assert!(
        !guard_accepts(None),
        "an undeclared contract version must fail closed"
    );
    emit(r#"{"id":"scenario_guard_reject","branch":"reject","outcome":"passed"}"#);
}

#[test]
#[ignore = "runner child: invoked by the scenario fixture as the sensor process"]
fn scenario_guard_malformed() {
    emit(r#"{"id":"scenario_guard_malformed","branch":"accept","outcome":"passed"}"#);
    println!("COVERAGE: {{not json");
}

/// A dry run executes nothing, so it can never satisfy an enforced scenario —
/// and it must not write an artifact that a later `status` could read as green.
#[test]
fn an_enforced_mapping_is_never_passed_by_a_dry_run() {
    let mapping = format!(
        r#"{{"schema_version":1,"signal_set":"verification","enforce":true,
        "requirements":[{{"id":"guard.add","source":"plans/contract.md",
        "scenarios":[{}]}}]}}"#,
        binding(
            "guard.add.accept",
            "guard",
            "scenario_guard_accept",
            "accept"
        )
    );
    let (_dir, root) = repo(
        &[Sensor {
            name: "guard",
            child: "scenario_guard_accept",
        }],
        &mapping,
    );
    let (code, out, err) = run(harness(&root).args([
        "verify",
        "--set",
        "verification",
        "--dry-run",
        "--format",
        "json",
    ]));
    assert_eq!(code, Some(1), "{out}\n{err}");
    assert!(
        !root.join(".do-harness/evidence.verification.json").exists(),
        "a dry run must write no evidence a later status could read"
    );
    // The sensor itself never ran, so the row cannot be a pass.
    let report = status(&root, 1);
    assert_eq!(report["state"], "missing", "{report}");
}
