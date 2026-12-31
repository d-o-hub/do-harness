//! Unit table for the synchronous configuration load (#891).
//!
//! One question per case: which failures may fall back to the built-in pack?
//! Exactly one — a *missing* optional file. Every other control here is a
//! failure that used to select the default silently, so a command could run
//! under a policy the repository never resolved.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{load_sync, read};

/// A workspace with no `do-harness.toml` still gets the built-in pack.
#[test]
fn a_missing_file_is_the_only_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = load_sync(dir.path()).unwrap();
    assert_eq!(cfg.sensors.len(), 10);
    assert_eq!(cfg.pr.author_policy.as_str(), "owned");
}

/// Bytes that are not UTF-8 are a read failure, not an absent file.
///
/// `read_to_string` reports `InvalidData` here, which the previous fallback
/// treated exactly like a missing file.
#[test]
fn invalid_utf8_is_a_reading_error_naming_the_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("do-harness.toml"), [0xff_u8, 0xfe, b'\n']).unwrap();
    let error = load_sync(dir.path()).unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("failed to read config file"), "{message}");
    assert!(message.contains("do-harness.toml"), "{message}");
}

/// A directory named `do-harness.toml` is portable evidence of the same class.
#[test]
fn a_directory_named_like_the_file_is_a_reading_error() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("do-harness.toml")).unwrap();
    let error = load_sync(dir.path()).unwrap_err();
    assert!(
        format!("{error:#}").contains("failed to read config file"),
        "{error:#}"
    );
    assert!(read(dir.path(), None).is_err());
}

/// Malformed text keeps the diagnostic the async loader already gives.
#[test]
fn malformed_text_names_the_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("do-harness.toml"), "language = \n").unwrap();
    let error = load_sync(dir.path()).unwrap_err();
    assert!(
        format!("{error:#}").contains("invalid config file"),
        "{error:#}"
    );
}

/// A valid file is read, so the fail-closed rule did not break the happy path.
#[test]
fn a_valid_file_is_loaded() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("do-harness.toml"),
        "[pr]\nauthor_policy = \"owned-or-external-green\"\n",
    )
    .unwrap();
    let cfg = load_sync(dir.path()).unwrap();
    assert_eq!(cfg.pr.author_policy.as_str(), "owned-or-external-green");
    assert!(read(dir.path(), None).unwrap().is_some());
}
