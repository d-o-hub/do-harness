//! Configuration tests for the optional `[eval-plan]` table (#883).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::EvalPlanConfig;
use super::parse_str;

/// Parses a config that declares `table` as its `[eval-plan]` body.
fn parse(table: &str) -> anyhow::Result<EvalPlanConfig> {
    let text = format!("{table}\n[[sensors]]\nname = \"noop\"\nargv = [\"true\"]\n");
    Ok(parse_str(&text)?.eval_plan)
}

/// A valid mapping table: one shared dependency, two dependents.
const VALID: &str = r#"
[eval-plan]
version = 1

[[eval-plan.mappings]]
id = "shared"
paths = ["src/shared/**"]
skills = ["harness"]
fixtures = ["shared-cases"]

[[eval-plan.mappings]]
id = "first"
paths = ["src/first/**"]
skills = ["pr-triage"]
depends-on = ["shared"]

[[eval-plan.mappings]]
id = "second"
paths = ["src/second/*.rs"]
skills = ["skill-creator"]
depends-on = ["shared"]
"#;

#[test]
fn absent_table_is_empty_and_round_trips() {
    let config = parse("").expect("a config without the table parses");
    assert!(config.is_empty());
    let rendered = toml::to_string(&config).expect("render");
    assert!(
        rendered.is_empty(),
        "an absent table must not be serialized: {rendered:?}"
    );
}

#[test]
fn versioned_table_parses() {
    let config = parse(VALID).expect("valid table");
    assert_eq!(config.version, Some(1));
    assert_eq!(config.mappings.len(), 3);
    assert_eq!(config.mappings[0].id, "shared");
    assert_eq!(config.mappings[0].fixtures, vec!["shared-cases".to_owned()]);
    assert_eq!(config.mappings[1].depends_on, vec!["shared".to_owned()]);
}

#[test]
fn mappings_without_a_version_are_rejected() {
    let error = parse(
        r#"
[eval-plan]
[[eval-plan.mappings]]
id = "a"
paths = ["src/**"]
skills = ["harness"]
"#,
    )
    .expect_err("an unversioned table is a mistake");
    assert!(
        error.to_string().contains("no `version`"),
        "the message names the missing key: {error}"
    );
}

#[test]
fn a_newer_version_fails_closed() {
    let error = parse(
        r#"
[eval-plan]
version = 2
[[eval-plan.mappings]]
id = "a"
paths = ["src/**"]
skills = ["harness"]
"#,
    )
    .expect_err("a future version is not guessable");
    assert!(
        error.to_string().contains("understands version 1"),
        "the message names the supported version: {error}"
    );
}

#[test]
fn a_version_without_mappings_is_rejected() {
    let error = parse("[eval-plan]\nversion = 1\n").expect_err("an empty table maps nothing");
    assert!(error.to_string().contains("no [[eval-plan.mappings]]"));
}

#[test]
fn duplicate_ids_are_rejected() {
    let error = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "same"
paths = ["src/a/**"]
skills = ["harness"]
[[eval-plan.mappings]]
id = "same"
paths = ["src/b/**"]
skills = ["pr-triage"]
"#,
    )
    .expect_err("duplicate ids make depends-on ambiguous");
    assert!(error.to_string().contains("declared more than once"));
}

#[test]
fn unknown_dependencies_are_rejected() {
    let error = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "a"
paths = ["src/**"]
skills = ["harness"]
depends-on = ["missing"]
"#,
    )
    .expect_err("a dangling dependency cannot be resolved");
    assert!(error.to_string().contains("which no mapping declares"));
}

#[test]
fn a_self_dependency_is_rejected() {
    let error = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "a"
paths = ["src/**"]
skills = ["harness"]
depends-on = ["a"]
"#,
    )
    .expect_err("a mapping cannot depend on itself");
    assert!(error.to_string().contains("depends on itself"));
}

#[test]
fn dependency_cycles_are_rejected_with_the_ids() {
    let error = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "a"
paths = ["src/a/**"]
skills = ["harness"]
depends-on = ["b"]
[[eval-plan.mappings]]
id = "b"
paths = ["src/b/**"]
skills = ["pr-triage"]
depends-on = ["a"]
"#,
    )
    .expect_err("a cycle can never resolve");
    let message = error.to_string();
    assert!(message.contains("cycle"), "{message}");
    assert!(message.contains('a') && message.contains('b'), "{message}");
}

#[test]
fn empty_paths_skills_and_bad_globs_are_rejected() {
    let empty_paths = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "a"
paths = []
skills = ["harness"]
"#,
    )
    .expect_err("a mapping without paths covers nothing");
    assert!(empty_paths.to_string().contains("no `paths`"));

    let empty_skills = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "a"
paths = ["src/**"]
skills = []
"#,
    )
    .expect_err("a mapping without skills selects nothing");
    assert!(empty_skills.to_string().contains("no `skills`"));

    let bad_glob = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "a"
paths = ["src/[**"]
skills = ["harness"]
"#,
    )
    .expect_err("an uncompilable glob can never match");
    assert!(bad_glob.to_string().contains("invalid path glob"));
}

#[test]
fn unknown_keys_fail_closed() {
    let error = parse(
        r#"
[eval-plan]
version = 1
[[eval-plan.mappings]]
id = "a"
paths = ["src/**"]
skills = ["harness"]
pathz = ["typo"]
"#,
    )
    .expect_err("a misspelled key must not be ignored");
    assert!(
        error.to_string().contains("unknown field"),
        "serde names the field: {error}"
    );
}
