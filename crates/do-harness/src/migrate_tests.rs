//! Unit tests for `do-harness migrate` (`migrate.rs`).
//!
//! The plan is text-scoped, so the proof that the migrated text is a
//! configuration this binary accepts is its own step; these fixtures pin both
//! the proof and the plan it guards.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn a_current_file_is_a_noop() {
    let plan = plan("schema-version = 1\n").unwrap();
    assert!(plan.is_noop());
    assert!(plan.applicable);
}

#[test]
fn an_absent_version_is_inserted_before_the_first_table() {
    let text = "# comment\nlanguage = \"rust\"\n\n[hooks]\npre-commit = []\n";
    let plan = plan(text).unwrap();
    assert_eq!(plan.from, 0);
    assert!(plan.changes.iter().any(|change| change.line == 0
        && change.after == format!("schema-version = {CONFIG_SCHEMA_VERSION}")));
    let migrated = apply(text, &plan).unwrap();
    // The key goes before the first table, after the leading scalar keys.
    assert_eq!(
        migrated,
        "# comment\nlanguage = \"rust\"\n\nschema-version = 1\n[hooks]\npre-commit = []\n"
    );
}

#[test]
fn the_deprecated_alias_becomes_severity() {
    let text = "[[sensors]]\nname = \"x\"\nargv = [\"true\"]\nallow_failure = true\n";
    let plan = plan(text).unwrap();
    let migrated = apply(text, &plan).unwrap();
    assert!(migrated.contains("severity = \"warn\""), "{migrated}");
    assert!(!migrated.contains("allow_failure"), "{migrated}");
}

#[test]
fn a_disabled_alias_is_removed() {
    let text = "[[sensors]]\nname = \"x\"\nargv = [\"true\"]\nallow_failure = false\n";
    let plan = plan(text).unwrap();
    let migrated = apply(text, &plan).unwrap();
    assert!(!migrated.contains("allow_failure"), "{migrated}");
    assert!(!migrated.contains("severity = \"warn\""), "{migrated}");
}

#[test]
fn both_keys_in_one_block_is_a_conflict() {
    let text = "[[sensors]]\nname = \"x\"\nseverity = \"error\"\nallow_failure = true\n";
    let plan = plan(text).unwrap();
    assert!(!plan.applicable);
    assert_eq!(plan.conflicts.len(), 1);
    assert!(
        apply(text, &plan).is_ok(),
        "apply itself is still deterministic"
    );
}

#[test]
fn the_json_report_keeps_the_plan_keys_top_level() {
    let plan = plan("schema-version = 1\n").unwrap();
    let report = Report {
        schema_version: plan.from,
        applied: false,
        plan: &plan,
    };
    let value = serde_json::to_value(&report).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["applied"], false);
    assert_eq!(value["from"], 1);
    assert_eq!(value["to"], CONFIG_SCHEMA_VERSION);
    assert_eq!(value["changes"], serde_json::json!([]));
    assert_eq!(value["conflicts"], serde_json::json!([]));
    assert_eq!(value["applicable"], true);
    assert!(
        value.get("plan").is_none(),
        "the plan is flattened, not nested: {value}"
    );
}

#[test]
fn a_newer_schema_is_refused() {
    let error = plan(&format!("schema-version = {}\n", CONFIG_SCHEMA_VERSION + 1)).unwrap_err();
    assert!(error.to_string().contains("upgrade do-harness"), "{error}");
}

#[test]
fn invalid_toml_is_refused_before_any_change() {
    let error = plan("[[sensors]\n").unwrap_err();
    assert!(error.to_string().contains("not valid TOML"), "{error}");
}

#[test]
fn a_legacy_layout_is_refused_instead_of_promised() {
    let dir = tempfile::tempdir().unwrap();
    let text = "[harness]\nlanguage = \"generic\"\n\n[sensors.check]\nargv = [\"true\"]\n";
    let mut plan = plan(text).unwrap();
    assert!(
        plan.conflicts.is_empty(),
        "the text-scoped plan cannot see the layout"
    );
    prove_applicable(dir.path(), text, &mut plan);
    assert!(!plan.applicable, "an unparsable result is not applicable");
    assert_eq!(plan.conflicts.len(), 1);
    assert!(
        plan.conflicts[0].contains("unknown field `harness`"),
        "{:?}",
        plan.conflicts
    );
}

#[test]
fn a_proven_plan_stays_applicable() {
    let dir = tempfile::tempdir().unwrap();
    let text = "language = \"generic\"\n\n[[sensors]]\nname = \"x\"\nargv = [\"true\"]\n";
    let mut plan = plan(text).unwrap();
    prove_applicable(dir.path(), text, &mut plan);
    assert!(plan.applicable);
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
}

#[test]
fn a_stale_plan_cannot_write() {
    let text = "[[sensors]]\nname = \"x\"\nallow_failure = true\n";
    let plan = plan(text).unwrap();
    let changed = text.replace("allow_failure = true", "allow_failure = false");
    let error = apply(&changed, &plan).unwrap_err();
    assert!(
        error.to_string().contains("changed while migrating"),
        "{error}"
    );
}
