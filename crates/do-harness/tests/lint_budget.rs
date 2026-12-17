//! Acceptance fixtures for the `[guides]` instruction budget in `do-harness lint`.
//!
//! A client limits project instructions in bytes, so the contract is measured in
//! bytes: the exact limit passes, one byte over fails, multibyte text counts as
//! the bytes it occupies rather than the characters a reader sees, and a nested
//! guide pays for its ancestors plus the separator between them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::path::Path;

use serde_json::Value;

mod support;

use support::{harness, run};

const SENSOR: &str = r#"
[signal-sets]
all = ["harness-sensor"]

[[sensors]]
name = "harness-sensor"
argv = ["true"]
"#;

/// A guide layer that is clean on every other code, so an exit code pins the
/// budget rule and nothing else.
fn fixture(budget: Option<usize>) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let mut config = SENSOR.to_owned();
    if let Some(budget) = budget {
        let _ = write!(config, "\n[guides]\nbudget-bytes = {budget}\n");
    }
    std::fs::write(root.join("do-harness.toml"), config).unwrap();
    let skill = root.join(".agents/skills/harness-sensor");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# harness-sensor\n").unwrap();
    (dir, root)
}

fn guide(body: &str) -> String {
    format!("# Contract\n\nSee `.agents/skills/harness-sensor/SKILL.md` for guidance.\n\n{body}")
}

fn lint(root: &Path) -> (Option<i32>, Value) {
    let (code, stdout, stderr) = run(harness(root).args(["lint", "--format", "json"]));
    let report: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| {
        panic!("lint did not emit json ({error}): stdout={stdout} stderr={stderr}")
    });
    (code, report)
}

fn codes(report: &Value) -> Vec<String> {
    report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|item| item["code"].as_str().expect("code").to_owned())
        .collect()
}

#[test]
fn a_guide_at_exactly_the_budget_passes() {
    let body = guide("");
    let (_dir, root) = fixture(Some(body.len()));
    std::fs::write(root.join("AGENTS.md"), &body).unwrap();
    let (code, report) = lint(&root);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["guides"][0]["bytes"], serde_json::json!(body.len()));
    assert_eq!(
        report["guides"][0]["loaded_bytes"],
        serde_json::json!(body.len())
    );
    assert_eq!(report["budget_bytes"], serde_json::json!(body.len()));
    assert!(codes(&report).is_empty(), "{report}");
}

#[test]
fn one_byte_over_the_budget_is_an_error() {
    let body = guide("");
    let (_dir, root) = fixture(Some(body.len() - 1));
    std::fs::write(root.join("AGENTS.md"), &body).unwrap();
    let (code, report) = lint(&root);
    assert_eq!(code, Some(1), "one byte over must fail: {report}");
    let found = codes(&report);
    assert!(found.contains(&"guide-over-budget".to_owned()), "{report}");
    assert_eq!(report["errors"], serde_json::json!(1), "{report}");
    let path = report["diagnostics"][0]["path"].as_str().expect("path");
    assert_eq!(path, "AGENTS.md");
}

#[test]
fn multibyte_text_is_measured_in_bytes() {
    // `é` is two UTF-8 bytes and one character, so a character-count budget
    // accepts a payload a byte-counting client truncates.
    let body = guide("Résumé — naïve café.\n");
    assert!(
        body.len() > body.chars().count(),
        "fixture must be multibyte"
    );
    let (_dir, root) = fixture(Some(body.chars().count()));
    std::fs::write(root.join("AGENTS.md"), &body).unwrap();
    let (code, report) = lint(&root);
    assert_eq!(
        code,
        Some(1),
        "a character budget must not accept: {report}"
    );
    assert!(
        codes(&report).contains(&"guide-over-budget".to_owned()),
        "{report}"
    );
    assert_eq!(report["guides"][0]["bytes"], serde_json::json!(body.len()));
}

#[test]
fn a_nested_guide_pays_for_its_ancestor_and_the_separator() {
    let root_body = guide("");
    let nested_body = "# Nested\n\nLocal rule for this directory only.\n";
    let combined = root_body.len() + 1 + nested_body.len();
    let (_dir, root) = fixture(Some(combined));
    std::fs::write(root.join("AGENTS.md"), &root_body).unwrap();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("sub/AGENTS.md"), nested_body).unwrap();
    let (code, report) = lint(&root);
    assert_eq!(code, Some(0), "the separator counts: {report}");
    let nested = report["guides"]
        .as_array()
        .expect("guides")
        .iter()
        .find(|item| item["path"] == serde_json::json!("sub/AGENTS.md"))
        .expect("nested measurement");
    assert_eq!(nested["bytes"], serde_json::json!(nested_body.len()));
    assert_eq!(nested["loaded_bytes"], serde_json::json!(combined));

    // Dropping one byte makes the nested payload over, and the root still fits,
    // so the diagnostic names the nested file rather than blaming the ancestor.
    let (_dir, over) = fixture(Some(combined - 1));
    std::fs::write(over.join("AGENTS.md"), &root_body).unwrap();
    std::fs::create_dir_all(over.join("sub")).unwrap();
    std::fs::write(over.join("sub/AGENTS.md"), nested_body).unwrap();
    let (code, report) = lint(&over);
    assert_eq!(code, Some(1), "{report}");
    let offending = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .find(|item| item["code"] == serde_json::json!("guide-over-budget"))
        .expect("guide-over-budget");
    assert_eq!(offending["path"], serde_json::json!("sub/AGENTS.md"));
}

#[test]
fn no_declared_budget_measures_without_reporting() {
    let body = guide("");
    let (_dir, root) = fixture(None);
    std::fs::write(root.join("AGENTS.md"), &body).unwrap();
    let (code, report) = lint(&root);
    assert_eq!(code, Some(0), "an absent budget must not gate: {report}");
    assert_eq!(report["budget_bytes"], Value::Null);
    assert_eq!(report["guides"][0]["bytes"], serde_json::json!(body.len()));
    assert!(codes(&report).is_empty(), "{report}");
}

#[test]
fn a_zero_budget_is_a_configuration_error() {
    let body = guide("");
    let (_dir, root) = fixture(Some(0));
    std::fs::write(root.join("AGENTS.md"), &body).unwrap();
    let (code, _stdout, stderr) = run(harness(&root).arg("lint"));
    assert_eq!(code, Some(2), "a zero budget is a usage error: {stderr}");
    assert!(stderr.contains("budget-bytes"), "{stderr}");
}

#[test]
fn the_budget_rule_is_selectable_on_its_own() {
    let body = guide("");
    let (_dir, root) = fixture(Some(body.len() - 1));
    std::fs::write(root.join("AGENTS.md"), &body).unwrap();
    let (code, stdout, stderr) =
        run(harness(&root).args(["lint", "--format", "json", "--only", "guide-over-budget"]));
    assert_eq!(code, Some(1), "{stderr}\n{stdout}");
    let report: Value = serde_json::from_str(&stdout).expect("lint json");
    assert_eq!(codes(&report), vec!["guide-over-budget".to_owned()]);
}

/// A scaffolded guide is shipped, not read beside the root guide, so it must
/// not be charged for an entry point no agent loads with it.
#[test]
fn an_excluded_guide_starts_its_own_payload() {
    let root_body = guide("");
    let nested_body = "# Scaffold\n\nShipped to adopters.\n";
    let combined = root_body.len() + 1 + nested_body.len();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::write(
        root.join("do-harness.toml"),
        format!(
            "{SENSOR}\n[guides]\nbudget-bytes = {}\nexclude = [\"templates/**\"]\n",
            combined - 1
        ),
    )
    .unwrap();
    let skill = root.join(".agents/skills/harness-sensor");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# harness-sensor\n").unwrap();
    std::fs::write(root.join("AGENTS.md"), &root_body).unwrap();
    std::fs::create_dir_all(root.join("templates")).unwrap();
    std::fs::write(root.join("templates/AGENTS.md"), nested_body).unwrap();

    let (code, report) = lint(&root);
    assert_eq!(code, Some(0), "an excluded guide stands alone: {report}");
    let nested = report["guides"]
        .as_array()
        .expect("guides")
        .iter()
        .find(|item| item["path"] == serde_json::json!("templates/AGENTS.md"))
        .expect("nested measurement");
    assert_eq!(
        nested["loaded_bytes"],
        serde_json::json!(nested_body.len()),
        "the excluded guide must not inherit the root payload: {report}"
    );
}

/// Every guide below one over-budget file crosses the budget inside that same
/// file, so the finding is reported once rather than once per descendant.
#[test]
fn one_crossing_file_is_reported_once() {
    let root_body = guide("");
    let sub_body = "# Sub\n\nLocal rule for the sub tree.\n";
    let a_body = "# A\n\nRule a.\n";
    let b_body = "# B\n\nRule b.\n";
    let budget = root_body.len() + 10;
    let (_dir, root) = fixture(Some(budget));
    std::fs::write(root.join("AGENTS.md"), &root_body).unwrap();
    for (path, body) in [
        ("sub/AGENTS.md", sub_body),
        ("sub/a/AGENTS.md", a_body),
        ("sub/b/AGENTS.md", b_body),
    ] {
        std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        std::fs::write(root.join(path), body).unwrap();
    }

    let (code, report) = lint(&root);
    assert_eq!(code, Some(1), "{report}");
    let crossings: Vec<&Value> = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter(|item| item["code"] == serde_json::json!("guide-over-budget"))
        .collect();
    assert_eq!(
        crossings.len(),
        1,
        "the same crossing file must be reported once: {report}"
    );
    assert_eq!(crossings[0]["path"], serde_json::json!("sub/AGENTS.md"));
    assert_eq!(report["errors"], serde_json::json!(1), "{report}");
}

/// A payload root restarts the payload, so a guide below an excluded one
/// inherits the excluded file instead of the repository entry point above it.
#[test]
fn a_guide_below_an_excluded_root_inherits_only_from_there() {
    let root_body = guide("");
    let scaffold_body = "# Scaffold\n\nShipped to adopters.\n";
    let nested_body = "# Nested\n\nLocal rule inside the scaffold.\n";
    let scaffold_payload = scaffold_body.len() + 1 + nested_body.len();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    std::fs::write(
        root.join("do-harness.toml"),
        format!(
            "{SENSOR}\n[guides]\nbudget-bytes = {scaffold_payload}\nexclude = \
             [\"templates/AGENTS.md\"]\n"
        ),
    )
    .unwrap();
    let skill = root.join(".agents/skills/harness-sensor");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# harness-sensor\n").unwrap();
    std::fs::write(root.join("AGENTS.md"), &root_body).unwrap();
    std::fs::create_dir_all(root.join("templates/lang")).unwrap();
    std::fs::write(root.join("templates/AGENTS.md"), scaffold_body).unwrap();
    std::fs::write(root.join("templates/lang/AGENTS.md"), nested_body).unwrap();

    let (code, report) = lint(&root);
    assert_eq!(code, Some(0), "the scaffold payload is its own: {report}");
    let nested = report["guides"]
        .as_array()
        .expect("guides")
        .iter()
        .find(|item| item["path"] == serde_json::json!("templates/lang/AGENTS.md"))
        .expect("nested measurement");
    assert_eq!(
        nested["loaded_bytes"],
        serde_json::json!(scaffold_payload),
        "the entry point above the payload root must not be charged: {report}"
    );
}

/// A pattern that cannot compile would silently widen to "no exclusions", so it
/// is a configuration error rather than a budget failure in a scaffolded tree.
#[test]
fn an_unparsable_exclude_pattern_is_a_configuration_error() {
    let body = guide("");
    let (_dir, root) = fixture(Some(body.len()));
    let config = std::fs::read_to_string(root.join("do-harness.toml")).unwrap();
    std::fs::write(
        root.join("do-harness.toml"),
        format!("{config}\nexclude = [\"templates/[**\"]\n"),
    )
    .unwrap();
    std::fs::write(root.join("AGENTS.md"), &body).unwrap();
    let (code, _stdout, stderr) = run(harness(&root).arg("lint"));
    assert_eq!(code, Some(2), "an unusable glob is a usage error: {stderr}");
    assert!(stderr.contains("exclude"), "{stderr}");
}
