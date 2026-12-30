#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::{read_pipe, run_bounded};

#[cfg(unix)]
const STALL_TIMEOUT: Duration = Duration::from_millis(200);
const KILL_DEADLINE: Duration = Duration::from_secs(10);
const BIG_OUTPUT_BYTES: usize = 1_000_000;
const FIXTURE_TIMEOUT: Duration = Duration::from_secs(2);
const FIXTURE_NATURAL_EXIT: Duration = Duration::from_secs(8);
const FIXTURE_WATCHDOG: Duration = Duration::from_secs(15);
const FIXTURE_CLEANUP: Duration = Duration::from_secs(2);
const FIXTURE_MODE: &str = "DO_HARNESS_INTERNAL_GH_FIXTURE_MODE";
const FIXTURE_TEST: &str = "gh::tests::fixture_entry";
const CHILD_PID_FILE: &str = "DO_HARNESS_INTERNAL_GH_CHILD_PID_FILE";
const HELPER_PID_FILE: &str = "DO_HARNESS_INTERNAL_GH_HELPER_PID_FILE";
const READY_FILE: &str = "DO_HARNESS_INTERNAL_GH_READY_FILE";
const INPUT_CAPTURE_FILE: &str = "DO_HARNESS_INTERNAL_GH_INPUT_CAPTURE_FILE";

fn run_with_watchdog(command: Command, body: Option<&str>, timeout: Duration) -> Result<Output> {
    let (sender, receiver) = mpsc::channel();
    let body = body.map(str::to_owned);
    thread::spawn(move || {
        let _ = sender.send(run_bounded(command, body.as_deref(), timeout, "fixture"));
    });
    receiver
        .recv_timeout(FIXTURE_WATCHDOG)
        .context("outer gh fixture watchdog expired")?
}

fn fixture_command(mode: &str) -> Command {
    let mut command = Command::new(crate::shell::self_executable().expect("test binary path"));
    command.args(["--nocapture", "--ignored", "--exact", FIXTURE_TEST]);
    command.env(FIXTURE_MODE, mode);
    command
}

fn write_pid(variable: &str) {
    let path = env::var_os(variable).expect("pid file path");
    fs::write(path, std::process::id().to_string()).expect("write pid file");
}

fn wait_for_file(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !path.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(path.exists(), "fixture did not create {}", path.display());
}

fn fixture_io() {
    let capture = env::var_os(INPUT_CAPTURE_FILE).expect("input capture path");
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let mut captured = Vec::new();
    let mut buffer = [0_u8; 8192];
    let stdout_bytes = [0xFF_u8; 8192];
    let stderr_bytes = [0xFE_u8; 8192];
    loop {
        let read = stdin.read(&mut buffer).expect("read fixture stdin");
        if read == 0 {
            break;
        }
        captured.extend_from_slice(&buffer[..read]);
        stdout
            .write_all(&stdout_bytes[..read])
            .expect("write stdout");
        stdout.flush().expect("flush stdout");
        stderr
            .write_all(&stderr_bytes[..read])
            .expect("write stderr");
        stderr.flush().expect("flush stderr");
    }
    fs::write(Path::new(&capture), captured).expect("capture fixture stdin");
}

#[test]
#[ignore = "subprocess fixture entry"]
fn fixture_entry() {
    let Ok(mode) = env::var(FIXTURE_MODE) else {
        return;
    };
    match mode.as_str() {
        "stdin" => thread::sleep(FIXTURE_NATURAL_EXIT),
        "descendant" => {
            write_pid(CHILD_PID_FILE);
            let mut helper = fixture_command("helper");
            helper
                .stdin(Stdio::null())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit());
            let helper = helper.spawn().expect("spawn output helper");
            let helper_pid = env::var_os(HELPER_PID_FILE).expect("helper pid file path");
            wait_for_file(Path::new(&helper_pid));
            std::mem::forget(helper);
            let ready = env::var_os(READY_FILE).expect("ready file path");
            fs::write(ready, "ready").expect("write ready file");
        }
        "helper" => {
            write_pid(HELPER_PID_FILE);
            thread::sleep(FIXTURE_NATURAL_EXIT);
        }
        "io" => fixture_io(),
        _ => panic!("unknown gh fixture mode: {mode}"),
    }
}

#[cfg(unix)]
fn process_is_running(pid: &str) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .expect("inspect fixture process");
    if !output.status.success() {
        return false;
    }
    let state = String::from_utf8_lossy(&output.stdout);
    state
        .lines()
        .next()
        .map(str::trim)
        .is_some_and(|state| !state.is_empty() && !state.starts_with('Z'))
}

#[cfg(windows)]
fn process_is_running(pid: &str) -> bool {
    let filter = format!("PID eq {pid}");
    let output = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH", "/FI", &filter])
        .output()
        .expect("list fixture process");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.split('"').nth(3) == Some(pid))
}

fn assert_process_exited(path: &Path) {
    let pid = fs::read_to_string(path).expect("read fixture pid");
    let pid = pid.trim();
    let deadline = Instant::now() + FIXTURE_CLEANUP;
    while process_is_running(pid) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!process_is_running(pid), "process {pid} is still running");
}

#[test]
fn stdin_write_uses_the_process_deadline() {
    let command = fixture_command("stdin");
    let body = "x".repeat(BIG_OUTPUT_BYTES);
    let started = Instant::now();
    let error = run_with_watchdog(command, Some(&body), FIXTURE_TIMEOUT).unwrap_err();
    assert!(
        error.to_string().contains("gh fixture timed out after"),
        "{error:?}"
    );
    assert!(started.elapsed() < FIXTURE_NATURAL_EXIT);
}

#[test]
fn descendant_pipes_use_the_process_deadline_and_are_cleaned_up() {
    let temp = tempfile::tempdir().expect("fixture tempdir");
    let child_pid = temp.path().join("child.pid");
    let helper_pid = temp.path().join("helper.pid");
    let ready = temp.path().join("ready");
    let mut command = fixture_command("descendant");
    command
        .env(CHILD_PID_FILE, &child_pid)
        .env(HELPER_PID_FILE, &helper_pid)
        .env(READY_FILE, &ready);
    let started = Instant::now();
    let error = run_with_watchdog(command, None, FIXTURE_TIMEOUT).unwrap_err();
    assert!(
        error.to_string().contains("gh fixture timed out after"),
        "{error:?}"
    );
    assert!(started.elapsed() < FIXTURE_NATURAL_EXIT);
    assert!(
        ready.exists(),
        "direct child did not exit before the deadline"
    );
    assert_process_exited(&child_pid);
    assert_process_exited(&helper_pid);
}

#[test]
fn simultaneous_input_and_output_complete_successfully() {
    let temp = tempfile::tempdir().expect("fixture tempdir");
    let capture = temp.path().join("input");
    let mut command = fixture_command("io");
    command.env(INPUT_CAPTURE_FILE, &capture);
    let body = "x".repeat(BIG_OUTPUT_BYTES);
    let output =
        run_with_watchdog(command, Some(&body), KILL_DEADLINE).expect("simultaneous fixture I/O");
    assert!(output.status.success());
    assert_eq!(
        fs::read(capture).expect("read captured input").as_slice(),
        body.as_bytes()
    );
    assert!(output.stdout.len() >= BIG_OUTPUT_BYTES);
    assert!(output.stdout.contains(&0xFF));
    assert!(output.stderr.len() >= BIG_OUTPUT_BYTES);
    assert!(output.stderr.contains(&0xFE));
}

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

struct FailingReader;

impl Read for FailingReader {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("injected reader failure"))
    }
}

#[test]
fn reader_errors_are_preserved() {
    let result = read_pipe(FailingReader).join().expect("join reader");
    let error = result.expect_err("reader failure should be returned");
    assert_eq!(error.kind(), io::ErrorKind::Other);
    assert!(error.to_string().contains("injected reader failure"));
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
