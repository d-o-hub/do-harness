#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{PolicyError, load_or_default};

#[test]
fn missing_file_yields_default_without_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let (cfg, bytes) = load_or_default(dir.path()).unwrap();
    assert!(bytes.is_none());
    assert!(!cfg.effective_sensors().is_empty());
}

#[test]
fn malformed_policy_surfaces_the_parse_cause() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("do-harness.toml"), "sensors = [[[").unwrap();
    let error = load_or_default(dir.path()).unwrap_err();
    assert!(matches!(error, PolicyError::Invalid(_)));
    let message = error.to_string();
    assert!(
        message.starts_with("invalid verification policy: "),
        "{message}"
    );
    assert!(
        message.len() > "invalid verification policy: ".len(),
        "{message}"
    );
}

#[test]
fn non_utf8_policy_is_an_encoding_error() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("do-harness.toml"), [0xff, 0xfe]).unwrap();
    let error = load_or_default(dir.path()).unwrap_err();
    assert!(matches!(error, PolicyError::Encoding(_)));
}
