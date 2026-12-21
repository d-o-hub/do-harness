//! Tests for the agent arm's per-trial client-state isolation (#805).
//!
//! The scrub is tested with synthetic inherited environments, never by
//! mutating the process environment: `std::env::set_var` is unsafe in this
//! edition and this crate forbids unsafe code.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;
use std::process::{Command, Stdio};

use super::{HOME_DIR, TMP_DIR, apply_isolation, isolate, validate_allowed_env};

/// A synthetic caller environment carrying state a trial may inherit.
fn synthetic_env() -> Vec<(OsString, OsString)> {
    vec![
        ("PATH".into(), "/usr/bin".into()),
        ("LANG".into(), "C.UTF-8".into()),
    ]
}

/// Runs a probe command through the applied isolation and returns its stdout.
///
/// Ambient state is injected with explicit `env` sets on the probe command:
/// `env_clear` must wipe them, so removing the clear makes the ambient
/// values reappear and the test fail — the synthetic snapshot alone could not
/// prove that, because the real parent environment never carries the markers.
fn probe(root: &std::path::Path, allowed: &[String], inherited: &[(OsString, OsString)]) -> String {
    let mut command = crate::shell::bash();
    command
        .arg("-c")
        .arg(
            "printf 'home=%s\nsecret=%s\npath=%s\nlang=%s\n' \"$HOME\" \"$DH_TEST_SECRET\" \
             \"${PATH:+set}\" \"$LANG\"",
        )
        .stdin(Stdio::null())
        .env("HOME", "/definitely-the-caller-home")
        .env("DH_TEST_SECRET", "ambient-secret-value");
    apply_isolation(&mut command, root, allowed, inherited).expect("isolation applies");
    let out = command.output().expect("probe runs");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn allowed_env_names_must_be_names() {
    assert!(validate_allowed_env(&["MY_TOKEN".to_owned()]).is_ok());
    let empty = validate_allowed_env(&["  ".to_owned()]).expect_err("empty name refused");
    assert!(empty.to_string().contains("empty name"), "{empty}");
    let assignment = validate_allowed_env(&["A=B".to_owned()]).expect_err("assignment refused");
    assert!(
        assignment.to_string().contains("names only"),
        "{assignment}"
    );
}

#[test]
fn isolate_creates_fresh_home_and_temp_per_root() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let mut command = Command::new("true");
    isolate(&mut command, first.path(), &[]).expect("first root isolated");
    isolate(&mut command, second.path(), &[]).expect("second root isolated");
    for root in [first.path(), second.path()] {
        assert!(
            root.join(HOME_DIR).is_dir(),
            "no HOME under {}",
            root.display()
        );
        assert!(
            root.join(TMP_DIR).is_dir(),
            "no temp under {}",
            root.display()
        );
    }
}

#[test]
fn a_scrubbed_trial_sees_a_fresh_home_and_no_ambient_credentials() {
    let root = tempfile::tempdir().unwrap();
    let stdout = probe(root.path(), &[], &synthetic_env());
    assert!(stdout.contains(HOME_DIR), "fresh HOME missing: {stdout}");
    assert!(
        !stdout.contains("ambient-secret-value"),
        "unnamed ambient credential reached the trial: {stdout}"
    );
    assert!(
        !stdout.contains("/definitely-the-caller-home"),
        "caller HOME reached the trial: {stdout}"
    );
    assert!(stdout.contains("path=set"), "PATH was scrubbed: {stdout}");
    assert!(
        stdout.contains("lang=C.UTF-8"),
        "locale was scrubbed: {stdout}"
    );
}

#[test]
fn an_explicitly_allowed_credential_survives_the_scrub() {
    let root = tempfile::tempdir().unwrap();
    let mut inherited = synthetic_env();
    inherited.push(("DH_TEST_SECRET".into(), "ambient-secret-value".into()));
    let allowed = ["DH_TEST_SECRET".to_owned()];
    let stdout = probe(root.path(), &allowed, &inherited);
    assert!(
        stdout.contains("ambient-secret-value"),
        "explicitly allowed credential was scrubbed: {stdout}"
    );
    assert!(stdout.contains(HOME_DIR), "fresh HOME missing: {stdout}");
}

#[test]
fn the_harness_contract_is_not_inherited_from_the_caller_shell() {
    let root = tempfile::tempdir().unwrap();
    let inherited = vec![(
        OsString::from("DO_HARNESS_BIN"),
        OsString::from("/stale/dev-shell/binary"),
    )];
    let mut command = crate::shell::bash();
    command
        .arg("-c")
        .arg("printf '%s' \"${DO_HARNESS_BIN:-unset}\"")
        .stdin(Stdio::null());
    apply_isolation(&mut command, root.path(), &[], &inherited).expect("isolation applies");
    let out = command.output().expect("probe runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        stdout, "unset",
        "a DO_HARNESS_* leftover survived the scrub"
    );
}
