//! Agent-process tests: exit handling, timeouts and bounded retention.
//!
//! Extracted from `agent.rs` unchanged so that module stays under the
//! decomposition band; the module path moved with the file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn agent_failure_surfaces_stderr_tail() {
    let dir = tempfile::tempdir().unwrap();
    let spec = AgentSpec {
        command: "echo boom-marker >&2; exit 3".to_owned(),
        timeout: Duration::from_secs(5),
        allowed_env: Vec::new(),
        executor: None,
    };
    let run = run_agent(&spec, "prompt", dir.path());
    assert!(run.present);
    assert!(!run.success);
    let detail = run.detail.expect("failure detail");
    assert!(detail.contains("boom-marker"), "detail: {detail}");
    assert!(detail.starts_with("agent command failed:"));
}

#[test]
fn agent_stdout_is_captured_for_assertions() {
    let dir = tempfile::tempdir().unwrap();
    let spec = AgentSpec {
        command: "printf 'final answer: 42\\n'".to_owned(),
        timeout: Duration::from_secs(5),
        allowed_env: Vec::new(),
        executor: None,
    };
    let run = run_agent(&spec, "prompt", dir.path());
    assert!(run.success, "detail: {:?}", run.detail);
    let saved = std::fs::read_to_string(dir.path().join("agent_stdout.txt")).unwrap();
    assert!(saved.contains("final answer: 42"));
}

#[test]
fn agent_receives_prompt_via_env_and_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let spec = AgentSpec {
        command: "printf '%s|' \"$DO_HARNESS_PROMPT\" > prompt.txt; cat >> prompt.txt".to_owned(),
        timeout: Duration::from_secs(5),
        allowed_env: Vec::new(),
        executor: None,
    };
    let run = run_agent(&spec, "hello-spike", dir.path());
    assert!(run.success, "detail: {:?}", run.detail);
    let seen = std::fs::read_to_string(dir.path().join("prompt.txt")).unwrap();
    assert_eq!(seen, "hello-spike|hello-spike");
}

#[test]
fn agent_timeout_kills_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let spec = AgentSpec {
        command: "sleep 30".to_owned(),
        timeout: Duration::from_millis(200),
        allowed_env: Vec::new(),
        executor: None,
    };
    let run = run_agent(&spec, "prompt", dir.path());
    assert!(run.present);
    assert!(!run.success);
    let detail = run.detail.expect("timeout detail");
    assert!(detail.contains("timed out"), "detail: {detail}");
}
