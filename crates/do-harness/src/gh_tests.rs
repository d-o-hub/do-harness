#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use super::run_bounded;

#[cfg(unix)]
const STALL_TIMEOUT: Duration = Duration::from_millis(200);
#[cfg(unix)]
const KILL_DEADLINE: Duration = Duration::from_secs(10);
#[cfg(unix)]
const BIG_OUTPUT_BYTES: usize = 1_000_000;

#[cfg(unix)]
#[test]
fn stalled_command_times_out_and_is_killed() {
    let mut command = Command::new("sleep");
    command.arg("30");
    let started = Instant::now();
    let error = run_bounded(command, None, STALL_TIMEOUT, "stall").unwrap_err();
    assert!(error.to_string().contains("gh stall timed out after"));
    assert!(started.elapsed() < KILL_DEADLINE);
}

#[cfg(unix)]
#[test]
fn large_output_does_not_deadlock() {
    let mut command = Command::new("sh");
    command.args(["-c", "head -c 1000000 /dev/zero"]);
    let output = run_bounded(command, None, KILL_DEADLINE, "big").unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout.len(), BIG_OUTPUT_BYTES);
}

#[test]
fn command_disables_prompts() {
    let command = super::command(std::path::Path::new("."));
    let prompt = command
        .get_envs()
        .find(|(key, _)| *key == "GH_PROMPT_DISABLED")
        .and_then(|(_, value)| value);
    assert_eq!(prompt, Some(std::ffi::OsStr::new("1")));
}
