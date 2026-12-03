#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;
use std::time::{Duration, Instant};

use super::{resolve_revision, run_git};

const STALL_TIMEOUT: Duration = Duration::from_millis(200);
const KILL_DEADLINE: Duration = Duration::from_secs(10);

#[test]
fn stalled_git_command_times_out() {
    let mut command = Command::new("sleep");
    command.arg("30");
    let started = Instant::now();
    let error = run_git(command, STALL_TIMEOUT).err().unwrap();
    assert!(error.to_string().contains("timed out"));
    assert!(started.elapsed() < KILL_DEADLINE);
}

#[test]
fn non_repository_is_a_usage_error() {
    let directory = tempfile::tempdir().unwrap();
    let error = resolve_revision(directory.path(), "HEAD").unwrap_err();
    assert!(error.to_string().contains("does not resolve to a commit"));
}
