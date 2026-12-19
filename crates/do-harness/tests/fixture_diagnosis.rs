//! A fixture that could not start a child must name the process table, never
//! the behaviour it failed to reach.
//!
//! Under process-table pressure a fixture's `fork` returns `EAGAIN`; the child
//! that did start can also lose a worker thread to it. Either way the run says
//! nothing about the code under test, so the panic has to carry the remedy
//! (`pids.max`, a reaping init) instead of an assertion about a verdict.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::panic::{AssertUnwindSafe, catch_unwind};

mod support;

use support::{EXHAUSTION_REMEDY, assert_exit, spawn_or_diagnose};

fn panic_message(failure: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = failure.downcast_ref::<String>() {
        return message.clone();
    }
    if let Some(message) = failure.downcast_ref::<&str>() {
        return (*message).to_owned();
    }
    panic!("panic payload is not a string");
}

#[test]
fn a_refused_spawn_names_the_process_table() {
    let refused = std::io::Error::from(std::io::ErrorKind::WouldBlock);
    let failure = catch_unwind(AssertUnwindSafe(|| {
        spawn_or_diagnose::<()>("spawn git", Err(refused));
    }))
    .expect_err("a refused spawn must not be reported as a success");
    let message = panic_message(failure.as_ref());
    assert!(
        message.contains(EXHAUSTION_REMEDY),
        "the diagnosis must name the remedy: {message}"
    );
    assert!(
        message.contains("pids.max") && message.contains("EAGAIN"),
        "the diagnosis must name the saturated limit: {message}"
    );
    assert!(
        message.starts_with("spawn git: "),
        "the diagnosis must keep the fixture that failed: {message}"
    );
}

#[test]
fn a_missing_program_keeps_its_plain_diagnosis() {
    let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory");
    let failure = catch_unwind(AssertUnwindSafe(|| {
        spawn_or_diagnose::<()>("spawn git", Err(missing));
    }))
    .expect_err("a missing program must not be reported as a success");
    let message = panic_message(failure.as_ref());
    assert_eq!(message, "spawn git: No such file or directory");
    assert!(
        !message.contains("pids.max"),
        "an unrelated failure must not borrow the process-table remedy: {message}"
    );
}

#[test]
fn a_verdict_is_not_a_failure() {
    assert_exit(
        "verify must decide pass/fail, not error",
        Some(1),
        &[0, 1],
        "RUN  probe",
        "",
    );
    assert_exit(
        "verify must decide pass/fail, not error",
        Some(0),
        &[0, 1],
        "PASS  probe",
        "",
    );
}

#[test]
fn an_abort_that_reported_exhaustion_names_the_process_table() {
    let stderr = "thread 'main' panicked at library/std/src/thread/functions.rs:131:29:\n\
                  failed to spawn thread: Os { code: 11, kind: WouldBlock, \
                  message: \"Resource temporarily unavailable\" }";
    let failure = catch_unwind(AssertUnwindSafe(|| {
        assert_exit(
            "verify must decide pass/fail, not error",
            Some(101),
            &[0, 1],
            "",
            stderr,
        );
    }))
    .expect_err("an aborted child must not be reported as a verdict");
    let message = panic_message(failure.as_ref());
    assert!(
        message.contains(EXHAUSTION_REMEDY),
        "the diagnosis must name the remedy: {message}"
    );
    assert!(
        message.contains("failed to spawn thread"),
        "the diagnosis must keep the child's own evidence: {message}"
    );
}

#[test]
fn an_ordinary_error_keeps_the_verdict_assertion() {
    let failure = catch_unwind(AssertUnwindSafe(|| {
        assert_exit(
            "verify must decide pass/fail, not error",
            Some(2),
            &[0, 1],
            "",
            "unknown key `sensor`",
        );
    }))
    .expect_err("a command error must not be reported as a verdict");
    let message = panic_message(failure.as_ref());
    assert!(
        message.starts_with("verify must decide pass/fail, not error:"),
        "{message}"
    );
    assert!(
        message.contains("unknown key `sensor`"),
        "the diagnosis must keep the child's own output: {message}"
    );
    assert!(
        !message.contains("pids.max"),
        "an ordinary error must not borrow the process-table remedy: {message}"
    );
}
