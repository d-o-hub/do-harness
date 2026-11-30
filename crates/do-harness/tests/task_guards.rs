//! Real CLI coverage for optional HTN task guards.
//!
//! The sensor fixture is the harness binary itself (`loc --strict`), not a shell
//! one-liner: a passing and a failing verdict have to be reachable on Linux,
//! macOS and Windows, and `sh -c` exists only on the first two. Writing a file
//! over the 500-line ceiling turns the sensor red; removing it turns it green.

#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

mod support;

use support::{git, harness, run};

/// The sensor under test: the harness's own LOC gate, so the fixture needs no
/// interpreter and no shell.
fn portable_sensor() -> String {
    // A TOML literal string: a Windows binary path contains backslashes, which a
    // basic string would interpret as escapes.
    format!(
        r#"
        language = "generic"
        [[sensors]]
        name = "smoke"
        argv = ['{}', 'loc', '--strict']
    "#,
        env!("CARGO_BIN_EXE_do-harness")
    )
}

/// The fixture configuration with a declared adoption-contract version.
///
/// The key is top-level, so it is written before the `[[sensors]]` table rather
/// than appended after it (where TOML would read it as a sensor field).
fn config_with_contract_version(version: &str) -> String {
    format!("contract_version = \"{version}\"\n{}", portable_sensor())
}

fn repo_with_policy(policy: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::create_dir(root.join("plans")).unwrap();
    std::fs::write(
        root.join("plans/methods.json"),
        r#"{
        "methods":[{"name":"pilot","preconditions":[],"subtasks":[
            {"name":"review","sensor":null,"spike_candidate":false}]}]}
    "#,
    )
    .unwrap();
    std::fs::write(root.join("plans/task-guards.json"), policy).unwrap();
    std::fs::write(root.join("do-harness.toml"), portable_sensor()).unwrap();
    // `loc` needs at least one scanned source file; an empty tree is an error,
    // not a pass, so the fixture ships one under the ceiling.
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/ok.rs"), "fn ok() {}\n").unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "-qm", "test: task guards"]);
    (dir, root)
}

/// An advance guard over the portable sensor.
fn advance_policy(mode: &str) -> String {
    format!(
        r#"{{
        "schema_version":1,"mode":"{mode}","bindings":[{{
            "method":"pilot","transition":"advance","subtask":"review",
            "all":[{{"predicate":"sensor.fresh_pass","sensor":"smoke"}}],
            "otherwise":"reject"}}]}}"#
    )
}

/// A method-level `add` guard over the configured adoption-contract version.
fn add_policy(mode: &str, version: &str) -> String {
    format!(
        r#"{{
        "schema_version":1,"mode":"{mode}","bindings":[{{
            "method":"pilot","transition":"add",
            "all":[{{"predicate":"config.contract_version","version":"{version}"}}],
            "otherwise":"reject"}}]}}"#
    )
}

fn command(root: &Path, args: &[&str], expected: i32) -> (String, String) {
    let (code, stdout, stderr) = run(harness(root).args(args));
    assert_eq!(code, Some(expected), "{args:?}\n{stdout}\n{stderr}");
    (stdout, stderr)
}

fn task_ids(root: &Path) -> Vec<i64> {
    let (stdout, _) = command(root, &["task", "list", "--format", "json"], 0);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    value["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task["id"].as_i64().unwrap())
        .collect()
}

fn context(root: &Path, id: i64) -> serde_json::Value {
    let (stdout, _) = command(
        root,
        &["task", "context", &id.to_string(), "--format", "json"],
        0,
    );
    serde_json::from_str(&stdout).unwrap()
}

/// Writes a source file over the LOC ceiling, which turns the fixture sensor red.
fn make_sensor_fail(root: &Path) {
    std::fs::write(root.join("src/oversized.rs"), "fn f() {}\n".repeat(600)).unwrap();
}

fn make_sensor_pass(root: &Path) {
    std::fs::remove_file(root.join("src/oversized.rs")).unwrap();
}

#[test]
fn enforced_guard_requires_fresh_evidence_for_the_current_task() {
    let (_dir, root) = repo_with_policy(&advance_policy("enforce"));
    for title in ["first", "parallel", "unrecorded"] {
        command(&root, &["task", "add", title, "--method", "pilot"], 0);
    }
    let before = command(&root, &["task", "show", "1", "--format", "json"], 0).0;

    let blocked = command(&root, &["task", "advance", "1"], 2).1;
    assert!(blocked.contains("unknown (evidence_missing)"), "{blocked}");

    make_sensor_fail(&root);
    command(&root, &["verify", "--record", "--task", "1"], 1);
    let blocked = command(&root, &["task", "advance", "1"], 2).1;
    assert!(blocked.contains("rejected (fresh_failure)"), "{blocked}");

    // Task 3 has no beats of its own. A passing beat recorded for task 1 is not
    // evidence for task 3, however fresh it is.
    make_sensor_pass(&root);
    command(&root, &["verify", "--record", "--task", "1"], 0);
    let blocked = command(&root, &["task", "advance", "3"], 2).1;
    assert!(blocked.contains("unknown (evidence_missing)"), "{blocked}");

    // The passing beat for task 1 goes stale when a policy input changes.
    let mut config = std::fs::read_to_string(root.join("do-harness.toml")).unwrap();
    config.push_str("\n# a policy edit after the beat\n");
    std::fs::write(root.join("do-harness.toml"), config).unwrap();
    let blocked = command(&root, &["task", "advance", "1"], 2).1;
    assert!(blocked.contains("unknown (evidence_stale)"), "{blocked}");

    command(&root, &["verify", "--record", "--task", "1"], 0);
    command(&root, &["task", "advance", "1", "--dry-run"], 0);
    assert_eq!(
        command(&root, &["task", "show", "1", "--format", "json"], 0).0,
        before,
        "a dry run must not change the task"
    );
    command(&root, &["task", "advance", "1"], 0);
}

#[test]
fn advisory_guard_reports_unknown_and_allows_the_existing_transition() {
    let (_dir, root) = repo_with_policy(&advance_policy("advisory"));
    command(&root, &["task", "add", "review", "--method", "pilot"], 0);
    let advisory = command(&root, &["task", "advance", "1"], 0).1;
    assert!(
        advisory.contains("guard advisory sensor.fresh_pass smoke Unknown (evidence_missing)"),
        "{advisory}"
    );
}

#[test]
fn an_enforced_add_guard_refuses_a_mismatched_contract_version() {
    let (_dir, root) = repo_with_policy(&add_policy("enforce", "0.2.0"));
    std::fs::write(
        root.join("do-harness.toml"),
        config_with_contract_version("0.1.0"),
    )
    .unwrap();

    // The dry run comes first, on a repository that has never opened a writer:
    // it performs the same gate and creates nothing at all, not even the state
    // database a migrated connection would create.
    let refused = command(
        &root,
        &["task", "add", "review", "--method", "pilot", "--dry-run"],
        2,
    )
    .1;
    assert!(refused.contains("contract_version_mismatch"), "{refused}");
    assert!(
        !root.join(".do-harness/agent_state.db").exists(),
        "a refused dry run must not migrate or open a writer"
    );

    let refused = command(&root, &["task", "add", "review", "--method", "pilot"], 2).1;
    assert!(
        refused.contains("config.contract_version rejected (contract_version_mismatch)"),
        "{refused}"
    );
    assert!(
        refused.contains("required 0.2.0, declared 0.1.0"),
        "the refusal must name both versions: {refused}"
    );
    assert!(
        task_ids(&root).is_empty(),
        "a refused add must not create a task row"
    );
}

#[test]
fn an_enforced_add_guard_refuses_an_undeclared_contract_version() {
    let (_dir, root) = repo_with_policy(&add_policy("enforce", "0.2.0"));
    let refused = command(&root, &["task", "add", "review", "--method", "pilot"], 2).1;
    assert!(
        refused.contains("unknown (contract_version_unavailable)"),
        "an undeclared contract version fails closed: {refused}"
    );
    assert!(refused.contains("declared unset"), "{refused}");
    assert_eq!(task_ids(&root), Vec::<i64>::new());
}

#[test]
fn a_matching_contract_version_allows_the_add() {
    let (_dir, root) = repo_with_policy(&add_policy("enforce", "0.2.0"));
    std::fs::write(
        root.join("do-harness.toml"),
        config_with_contract_version("0.2.0"),
    )
    .unwrap();
    command(&root, &["task", "add", "review", "--method", "pilot"], 0);
    assert_eq!(task_ids(&root), vec![1]);
}

#[test]
fn an_advisory_add_guard_reports_and_allows() {
    let (_dir, root) = repo_with_policy(&add_policy("advisory", "0.2.0"));
    std::fs::write(
        root.join("do-harness.toml"),
        config_with_contract_version("0.1.0"),
    )
    .unwrap();
    let (_, advisory) = command(&root, &["task", "add", "review", "--method", "pilot"], 0);
    assert!(
        advisory.contains(
            "guard advisory config.contract_version Rejected required 0.2.0 declared 0.1.0"
        ),
        "{advisory}"
    );
    assert_eq!(task_ids(&root), vec![1]);
}

#[test]
fn an_add_guard_cannot_read_evidence_that_does_not_exist_yet() {
    let policy = r#"{
        "schema_version":1,"mode":"enforce","bindings":[{
            "method":"pilot","transition":"add",
            "all":[{"predicate":"sensor.fresh_pass","sensor":"smoke"}],
            "otherwise":"reject"}]}"#;
    let (_dir, root) = repo_with_policy(policy);
    let refused = command(&root, &["task", "add", "review", "--method", "pilot"], 2).1;
    assert!(
        refused.contains("sensor.fresh_pass cannot guard 'add'"),
        "{refused}"
    );
}

#[test]
fn an_add_guard_cannot_name_a_subtask() {
    let policy = r#"{
        "schema_version":1,"mode":"enforce","bindings":[{
            "method":"pilot","transition":"add","subtask":"review",
            "all":[{"predicate":"config.contract_version","version":"0.2.0"}],
            "otherwise":"reject"}]}"#;
    let (_dir, root) = repo_with_policy(policy);
    let refused = command(&root, &["task", "add", "review", "--method", "pilot"], 2).1;
    assert!(
        refused.contains("a method-level 'add' guard cannot name a subtask"),
        "{refused}"
    );
}

#[test]
fn a_guard_policy_must_be_a_bounded_regular_file() {
    let (_dir, root) = repo_with_policy(&advance_policy("enforce"));
    let policy_path = root.join("plans/task-guards.json");

    // A policy larger than the 256 KiB cap is refused rather than read.
    let oversized = format!(
        r#"{{"schema_version":1,"mode":"enforce","bindings":[],"pad":"{}"}}"#,
        "x".repeat(300 * 1024)
    );
    std::fs::write(&policy_path, oversized).unwrap();
    let refused = command(&root, &["task", "add", "review", "--method", "pilot"], 2).1;
    assert!(refused.contains("larger than"), "{refused}");

    // So is a policy that is not a regular file.
    std::fs::remove_file(&policy_path).unwrap();
    std::fs::create_dir(&policy_path).unwrap();
    let refused = command(&root, &["task", "add", "review", "--method", "pilot"], 2).1;
    assert!(refused.contains("must be a regular file"), "{refused}");
}

#[cfg(unix)]
#[test]
fn a_guard_policy_symlinked_outside_the_root_is_refused() {
    let (dir, root) = repo_with_policy(&advance_policy("enforce"));
    let outside = dir.path().join("outside-policy.json");
    std::fs::write(&outside, advance_policy("enforce")).unwrap();
    let policy_path = root.join("plans/task-guards.json");
    std::fs::remove_file(&policy_path).unwrap();
    std::os::unix::fs::symlink(&outside, &policy_path).unwrap();
    let refused = command(&root, &["task", "add", "review", "--method", "pilot"], 2).1;
    assert!(
        refused.contains("must be a regular file"),
        "a symlinked policy is not a regular file: {refused}"
    );
}

#[test]
fn task_context_reports_the_guards_that_apply() {
    let (_dir, root) = repo_with_policy(&advance_policy("enforce"));
    command(&root, &["task", "add", "review", "--method", "pilot"], 0);

    let document = context(&root, 1);
    let guards = document["guards"].as_array().unwrap();
    assert_eq!(guards.len(), 1, "{document}");
    assert_eq!(guards[0]["predicate"], "sensor.fresh_pass");
    assert_eq!(guards[0]["sensor"], "smoke");
    assert_eq!(guards[0]["enforce"], true);
    assert_eq!(guards[0]["verdict"], "unknown");
    assert_eq!(guards[0]["reason"], "evidence_missing");

    command(&root, &["verify", "--record", "--task", "1"], 0);
    let guards = context(&root, 1)["guards"].clone();
    assert_eq!(guards[0]["verdict"], "satisfied", "{guards}");
    assert_eq!(guards[0]["reason"], "fresh_pass");
}

#[test]
fn task_context_omits_guards_when_the_method_declares_none() {
    let (_dir, root) = repo_with_policy(&advance_policy("enforce"));
    // A method no binding names carries no guards, and the field is omitted
    // rather than reported empty.
    std::fs::write(
        root.join("plans/methods.json"),
        r#"{"methods":[
            {"name":"pilot","preconditions":[],"subtasks":[
                {"name":"review","sensor":null,"spike_candidate":false}]},
            {"name":"other","preconditions":[],"subtasks":[
                {"name":"step","sensor":null,"spike_candidate":false}]}]}"#,
    )
    .unwrap();
    command(&root, &["task", "add", "review", "--method", "other"], 0);
    let document = context(&root, 1);
    assert!(document.get("guards").is_none(), "{document}");
}
