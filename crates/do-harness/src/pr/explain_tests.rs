//! Unit table for `pr explain` (#891).
//!
//! The pilot's three claims, each proved in both directions: an invalid
//! declaration is a diagnostic naming the key and the accepted values with zero
//! `gh` involvement; valid inputs report the declared value, the default, the
//! override and the effective source; and the explanation creates no sweep state
//! and changes no file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use super::{ACCEPTED, Explanation, explain};
use crate::pr::author_policy::AuthorPolicy;

/// The explanation, or the diagnostic rendered as text (`CliError` carries no
/// `Debug`, so the tests compare messages instead).
fn explained(root: &Path, flag: Option<AuthorPolicy>) -> super::Explanation {
    explain(root, flag)
        .map_err(|error| format!("unexpected diagnostic: {error}"))
        .unwrap()
}

/// The diagnostic of a run that must fail.
fn rejected(root: &Path, flag: Option<AuthorPolicy>) -> String {
    match explain(root, flag) {
        Ok(explanation) => panic!("expected a diagnostic, got {explanation:?}"),
        Err(error) => error.to_string(),
    }
}

/// Writes a `do-harness.toml` carrying `body`.
fn config(root: &Path, body: &str) {
    std::fs::write(root.join("do-harness.toml"), body).unwrap();
}

/// Every path under `root`, sorted, for an unchanged-tree assertion.
fn tree(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path.clone());
            }
            found.push(path.strip_prefix(root).unwrap().display().to_string());
        }
    }
    found.sort();
    found
}

#[test]
fn a_repository_without_the_key_uses_the_default_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let explanation = explained(dir.path(), None);
    assert_eq!(explanation.declared, None);
    assert_eq!(explanation.override_value, None);
    assert_eq!(explanation.effective, "owned");
    assert_eq!(explanation.effective_source, "default");
    assert_eq!(explanation.default, "owned");
}

#[test]
fn a_declared_policy_is_reported_with_its_source() {
    let dir = tempfile::tempdir().unwrap();
    config(
        dir.path(),
        "[pr]\nauthor_policy = \"owned-or-external-green\"\n",
    );
    let explanation = explained(dir.path(), None);
    assert_eq!(
        explanation.declared.as_deref(),
        Some("owned-or-external-green")
    );
    assert_eq!(explanation.effective, "owned-or-external-green");
    assert_eq!(explanation.effective_source, "repository");
}

#[test]
fn a_declared_default_is_still_a_declaration_not_a_default() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\nauthor_policy = \"owned\"\n");
    let explanation = explained(dir.path(), None);
    assert_eq!(explanation.declared.as_deref(), Some("owned"));
    assert_eq!(explanation.effective_source, "repository");
}

#[test]
fn the_flag_wins_and_the_declared_value_is_still_shown() {
    let dir = tempfile::tempdir().unwrap();
    config(
        dir.path(),
        "[pr]\nauthor_policy = \"owned-or-external-green\"\n",
    );
    let explanation = explained(dir.path(), Some(AuthorPolicy::Owned));
    assert_eq!(
        explanation.declared.as_deref(),
        Some("owned-or-external-green")
    );
    assert_eq!(explanation.override_value.as_deref(), Some("owned"));
    assert_eq!(explanation.effective, "owned");
    assert_eq!(explanation.effective_source, "flag");
}

#[test]
fn a_malformed_declaration_names_the_key_and_the_accepted_values() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\nauthor_policy = \"bogus\"\n");
    let message = rejected(dir.path(), None);
    assert!(message.contains("[pr] author_policy"), "{message}");
    assert!(message.contains("'bogus'"), "{message}");
    for accepted in ACCEPTED {
        assert!(
            message.contains(accepted),
            "{accepted} missing from {message}"
        );
    }
    assert!(message.contains("do-harness.toml"), "{message}");
}

#[test]
fn a_malformed_declaration_is_still_a_diagnostic_when_the_flag_is_valid() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\nauthor_policy = \"bogus\"\n");
    let message = rejected(dir.path(), Some(AuthorPolicy::Owned));
    assert!(message.contains("'bogus'"), "{message}");
}

#[test]
fn an_unrelated_config_failure_is_never_rewritten_as_a_policy_error() {
    let dir = tempfile::tempdir().unwrap();
    config(
        dir.path(),
        "[pr]\nauthor_policy = \"owned\"\nunknown-key = 1\n",
    );
    let message = rejected(dir.path(), None);
    assert!(!message.contains("is not one of"), "{message}");
    assert!(message.contains("do-harness.toml"), "{message}");
}

#[test]
fn explaining_writes_nothing_and_creates_no_sweep_state() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\nauthor_policy = \"owned\"\n");
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), "fn main() {}\n").unwrap();
    let before = tree(dir.path());
    let _ = explained(dir.path(), Some(AuthorPolicy::OwnedOrExternalGreen));
    let _ = explained(dir.path(), None);
    assert_eq!(tree(dir.path()), before);
    assert!(!dir.path().join(".do-harness").exists());
}

#[test]
fn the_json_shape_is_the_documented_one() {
    let dir = tempfile::tempdir().unwrap();
    config(
        dir.path(),
        "[pr]\nauthor_policy = \"owned-or-external-green\"\n",
    );
    let explanation: Explanation = explained(dir.path(), Some(AuthorPolicy::Owned));
    let json = serde_json::to_value(&explanation).unwrap();
    assert_eq!(json["operation"], "merge");
    assert_eq!(json["rule"], "author_policy");
    assert_eq!(json["declared"], "owned-or-external-green");
    assert_eq!(json["default"], "owned");
    assert_eq!(json["override"], "owned");
    assert_eq!(json["effective"], "owned");
    assert_eq!(json["effective_source"], "flag");
    assert_eq!(json["enforcement"], "cli");
    assert!(
        json["provider_rules"]
            .as_str()
            .unwrap()
            .contains("not evaluated")
    );
}

/// Malformed TOML is a diagnostic, not an absent declaration (#891).
///
/// The old path read the raw token best-effort: a parse failure returned `None`
/// and, because a valid flag resolves before the typed load, the report showed
/// `declared: not declared` for a file it never understood.
#[test]
fn malformed_toml_is_a_diagnostic_even_with_a_valid_flag() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr\nauthor_policy = \"owned\"\n");
    for flag in [None, Some(AuthorPolicy::Owned)] {
        let message = rejected(dir.path(), flag);
        assert!(message.contains("do-harness.toml"), "{message}");
    }
}

/// A non-string value is the same class: declared, and therefore not silent.
#[test]
fn a_non_string_value_is_a_diagnostic_even_with_a_valid_flag() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\nauthor_policy = 5\n");
    for flag in [None, Some(AuthorPolicy::OwnedOrExternalGreen)] {
        let message = rejected(dir.path(), flag);
        assert!(message.contains("do-harness.toml"), "{message}");
        assert!(message.contains("author_policy"), "{message}");
    }
}

/// A file whose bytes are not UTF-8 is a reading failure, not a default.
#[test]
fn an_unreadable_file_is_a_diagnostic_naming_the_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("do-harness.toml"), [0xff_u8, 0xfe]).unwrap();
    for flag in [None, Some(AuthorPolicy::Owned)] {
        let message = rejected(dir.path(), flag);
        assert!(message.contains("failed to read config file"), "{message}");
        assert!(message.contains("do-harness.toml"), "{message}");
    }
}

/// A `[pr]` table without the key declares nothing, so the source is `default`.
#[test]
fn a_pr_table_without_the_key_reports_the_default_source() {
    let dir = tempfile::tempdir().unwrap();
    config(dir.path(), "[pr]\n");
    let explanation = explained(dir.path(), None);
    assert_eq!(explanation.declared, None);
    assert_eq!(explanation.effective_source, "default");
}
