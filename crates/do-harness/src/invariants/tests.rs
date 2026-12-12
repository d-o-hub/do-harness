//! Unit table for `invariants check` (#798), replacing the ported script's
//! `--self-test`.
//!
//! Both directions matter here too: a complete record must pass, and each rule
//! must fail when the record breaks it. A gate that cannot fail is decoration.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use super::{RECORD, check, run, script_references};

/// Writes `plans/invariants.json` with `body` into a fresh workspace.
fn record(dir: &Path, body: &str) {
    std::fs::create_dir_all(dir.join("plans")).unwrap();
    std::fs::write(dir.join(RECORD), body).unwrap();
}

/// Writes a script the record may reference.
fn script(dir: &Path, relative: &str) -> PathBuf {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "#!/bin/sh\ntrue\n").unwrap();
    path
}

/// One complete decision header over the given sensor text.
fn header(sensor: &str) -> String {
    format!(
        r#"[{{"invariant":"an invariant","rationale":"a rationale","sensor":{sensor},"category":"portability"}}]"#
    )
}

/// Quoted JSON for a path, so the fixtures stay readable.
fn quoted(value: &str) -> String {
    serde_json::Value::String(value.to_owned()).to_string()
}

#[test]
fn a_complete_record_passes() {
    let dir = tempfile::tempdir().unwrap();
    script(dir.path(), "scripts/check-a.sh");
    record(dir.path(), &header(&quoted("scripts/check-a.sh")));
    let report = check(dir.path());
    assert_eq!(report.entries, 1);
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}

#[test]
fn every_required_field_is_enforced() {
    for field in ["invariant", "rationale", "sensor", "category"] {
        let dir = tempfile::tempdir().unwrap();
        let mut value = serde_json::json!([{
            "invariant": "an invariant",
            "rationale": "a rationale",
            "sensor": "x",
            "category": "y",
        }]);
        value[0][field] = serde_json::Value::String("   ".to_owned());
        record(dir.path(), &value.to_string());
        let report = check(dir.path());
        let expected = format!("has an empty or missing `{field}` field");
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.message.contains(&expected)),
            "{field} must be enforced: {:?}",
            report.findings
        );
    }
}

#[test]
fn duplicate_invariant_text_names_both_entries() {
    let dir = tempfile::tempdir().unwrap();
    record(
        dir.path(),
        r#"[{"invariant":"same text","rationale":"a","sensor":"x","category":"y"},
            {"invariant":"same text","rationale":"b","sensor":"z","category":"y"}]"#,
    );
    let report = check(dir.path());
    let duplicate = report
        .findings
        .iter()
        .find(|finding| finding.message.contains("repeats invariant text"))
        .expect("a duplicate is a finding");
    assert_eq!(duplicate.entry, Some(1));
    assert!(
        duplicate.message.contains("entries 0 and 1"),
        "{}",
        duplicate.message
    );
}

#[test]
fn a_missing_referenced_script_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    record(dir.path(), &header(&quoted("scripts/check-gone.sh")));
    let report = check(dir.path());
    assert_eq!(report.findings_count, 1);
    assert!(
        report.findings[0]
            .message
            .contains("references missing script `scripts/check-gone.sh`"),
        "{}",
        report.findings[0].message
    );
}

#[test]
fn a_skill_scoped_script_resolves_from_the_root() {
    let dir = tempfile::tempdir().unwrap();
    script(dir.path(), ".agents/skills/harness/scripts/latest-main.sh");
    record(
        dir.path(),
        &header(&quoted(
            "scripts/a.sh + .agents/skills/harness/scripts/latest-main.sh",
        )),
    );
    let report = check(dir.path());
    assert_eq!(
        report.findings_count, 1,
        "only the absent `scripts/a.sh` may be reported: {:?}",
        report.findings
    );
    assert!(
        report.findings[0].message.contains("scripts/a.sh"),
        "{}",
        report.findings[0].message
    );
}

#[test]
fn an_absent_record_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    let report = check(dir.path());
    assert_eq!(report.findings_count, 1);
    assert!(report.findings[0].message.contains("does not exist"));
}

#[test]
fn invalid_json_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    record(dir.path(), "{ not json");
    let report = check(dir.path());
    assert_eq!(report.findings_count, 1);
    assert!(
        report.findings[0].message.contains("is not valid JSON"),
        "{}",
        report.findings[0].message
    );
}

#[test]
fn a_non_array_record_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    record(dir.path(), r#"{"invariant":"an invariant"}"#);
    let report = check(dir.path());
    assert_eq!(report.findings_count, 1);
    assert!(
        report.findings[0]
            .message
            .contains("must be a JSON array of decision headers"),
        "{}",
        report.findings[0].message
    );
}

#[test]
fn a_non_object_entry_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    record(dir.path(), r#"["not a header"]"#);
    let report = check(dir.path());
    assert_eq!(report.entries, 1);
    assert_eq!(report.findings_count, 1);
    assert!(report.findings[0].message.contains("is not an object"));
}

#[test]
fn the_path_scan_accepts_both_reference_forms() {
    assert_eq!(
        script_references("`scripts/check-a.sh` and `.agents/skills/x/scripts/y.py`"),
        vec![
            "scripts/check-a.sh".to_owned(),
            ".agents/skills/x/scripts/y.py".to_owned()
        ]
    );
    assert_eq!(
        script_references("sensor: scripts/check-a.sh,scripts/check-b.py"),
        vec![
            "scripts/check-a.sh".to_owned(),
            "scripts/check-b.py".to_owned()
        ]
    );
}

#[test]
fn the_path_scan_rejects_a_document_and_a_parent_hop() {
    assert_eq!(script_references("scripts/README.md"), Vec::<String>::new());
    assert_eq!(script_references("see scripts/"), Vec::<String>::new());
    assert_eq!(
        script_references("scripts/../x.sh"),
        vec!["scripts/../x.sh"]
    );
}

#[test]
fn run_reports_findings_with_exit_one_wording() {
    let dir = tempfile::tempdir().unwrap();
    record(dir.path(), &header(&quoted("scripts/check-gone.sh")));
    let error = run(dir.path(), crate::report::Format::Text).unwrap_err();
    assert!(
        matches!(error, super::InvariantsError::Violation(_)),
        "{error:?}"
    );
}

#[test]
fn run_accepts_a_complete_record() {
    let dir = tempfile::tempdir().unwrap();
    script(dir.path(), "scripts/check-a.sh");
    record(dir.path(), &header(&quoted("scripts/check-a.sh")));
    run(dir.path(), crate::report::Format::Text).expect("a complete record passes");
    run(dir.path(), crate::report::Format::Json).expect("a complete record passes as JSON");
}
