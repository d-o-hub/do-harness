//! Tests for the read-only drift diagnostics.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use super::{Finding, analyze_skill};

async fn conn(root: &Path) -> do_harness_db::Connection {
    do_harness_db::connect_and_migrate(root)
        .await
        .expect("test database")
}

/// Writes a minimal skill and returns its directory.
fn write_skill(
    root: &Path,
    evals_json: &str,
    walkthrough: Option<&str>,
    skill_md: Option<&str>,
) -> std::path::PathBuf {
    let dir = root.join(".agents/skills/drift-demo");
    let evals = dir.join("evals");
    std::fs::create_dir_all(&evals).unwrap();
    std::fs::write(
        dir.join("SKILL.md"),
        skill_md.unwrap_or("---\nname: drift-demo\nlicense: Apache-2.0\n---\nBody.\n"),
    )
    .unwrap();
    std::fs::write(evals.join("evals.json"), evals_json).unwrap();
    if let Some(script) = walkthrough {
        std::fs::write(evals.join("walkthrough.sh"), script).unwrap();
    }
    dir
}

fn codes(findings: &[Finding]) -> Vec<&'static str> {
    findings.iter().map(|f| f.code).collect()
}

const CLEAN_FIXTURE: &str = r#"{
  "skill_name": "drift-demo",
  "evals": [
    {
      "id": 1,
      "prompt": "Exercise the release gate at docs/release-gate.md.",
      "expected_output": "The gate runs.",
      "files": [],
      "assertions": ["walk:", "contains:out.txt|ok"]
    }
  ]
}"#;

#[tokio::test(flavor = "current_thread")]
async fn clean_skill_reports_only_unblessed_grader() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("docs")).unwrap();
    // The mapped path must exist on disk and be named by a case to be covered.
    let dir = write_skill(
        root.path(),
        r#"{"skill_name":"drift-demo","evals":[
            {"id":1,"prompt":"Exercise docs/release-gate.md","expected_output":"ok",
             "files":[],"assertions":["contains:out.txt|ok"]}]}"#,
        Some("#!/bin/sh\nexit 0\n"),
        Some("---\nname: drift-demo\nlicense: Apache-2.0\n---\nUse `docs/release-gate.md`.\n"),
    );
    std::fs::create_dir_all(root.path().join("docs")).unwrap();
    std::fs::write(root.path().join("docs/release-gate.md"), "gate\n").unwrap();
    let drift = analyze_skill(root.path(), &dir, &conn(root.path()).await)
        .await
        .unwrap();
    assert_eq!(
        codes(&drift.findings),
        vec!["unblessed_grader"],
        "a never-blessed skill names its unverified identity and nothing else"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn duplicate_and_missing_case_ids_are_reported() {
    let root = tempfile::tempdir().unwrap();
    let dir = write_skill(
        root.path(),
        r#"{"skill_name":"drift-demo","evals":[
            {"id":1,"prompt":"a","expected_output":"a","files":[],"assertions":["contains:x|a"]},
            {"id":1,"prompt":"b","expected_output":"b","files":[],"assertions":["contains:x|b"]},
            {"id":3,"prompt":"c","expected_output":"c","files":[],"assertions":["contains:x|c"]}]}"#,
        None,
        None,
    );
    let drift = analyze_skill(root.path(), &dir, &conn(root.path()).await)
        .await
        .unwrap();
    assert!(codes(&drift.findings).contains(&"duplicate_case_id"));
    let missing = drift
        .findings
        .iter()
        .find(|f| f.code == "missing_case_id")
        .expect("missing id reported");
    assert!(missing.detail.contains('2'), "{}", missing.detail);
}

#[tokio::test(flavor = "current_thread")]
async fn ungraded_assertion_and_broken_walkthrough_are_reported() {
    let root = tempfile::tempdir().unwrap();
    let dir = write_skill(
        root.path(),
        r#"{"skill_name":"drift-demo","evals":[
            {"id":1,"prompt":"a","expected_output":"a","files":[],
             "assertions":["the run must mention provenance","walk:"]}]}"#,
        None,
        None,
    );
    let drift = analyze_skill(root.path(), &dir, &conn(root.path()).await)
        .await
        .unwrap();
    let ungraded = drift
        .findings
        .iter()
        .find(|f| f.code == "ungraded_assertion")
        .expect("ungraded assertion reported");
    assert!(
        ungraded.detail.contains("provenance"),
        "{}",
        ungraded.detail
    );
    assert!(codes(&drift.findings).contains(&"broken_grader_reference"));
}

#[tokio::test(flavor = "current_thread")]
async fn broken_agent_input_reference_is_reported() {
    let root = tempfile::tempdir().unwrap();
    let dir = write_skill(
        root.path(),
        r#"{"skill_name":"drift-demo","fixture_version":2,
            "agent_inputs":["docs/gone.md"],"evals":[
            {"id":1,"prompt":"a","expected_output":"a","files":[],
             "assertions":["contains:x|a"]}]}"#,
        None,
        None,
    );
    let drift = analyze_skill(root.path(), &dir, &conn(root.path()).await)
        .await
        .unwrap();
    assert!(codes(&drift.findings).contains(&"broken_fixture_reference"));
}

#[tokio::test(flavor = "current_thread")]
async fn uncovered_mapped_path_is_a_review_signal() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("docs")).unwrap();
    std::fs::write(root.path().join("docs/unmeasured.md"), "x\n").unwrap();
    std::fs::write(root.path().join("docs/release-gate.md"), "x\n").unwrap();
    let dir = write_skill(
        root.path(),
        CLEAN_FIXTURE,
        Some("#!/bin/sh\nexit 0\n"),
        Some(
            "---\nname: drift-demo\nlicense: Apache-2.0\n---\nSee `docs/release-gate.md` and \
             also `docs/unmeasured.md`.\n",
        ),
    );
    let drift = analyze_skill(root.path(), &dir, &conn(root.path()).await)
        .await
        .unwrap();
    let uncovered: Vec<_> = drift
        .findings
        .iter()
        .filter(|f| f.code == "uncovered_mapped_path")
        .collect();
    assert_eq!(uncovered.len(), 1, "{:?}", codes(&drift.findings));
    assert!(uncovered[0].detail.contains("docs/unmeasured.md"));
}

#[tokio::test(flavor = "current_thread")]
async fn grader_identity_drift_is_reported_after_a_bless() {
    let root = tempfile::tempdir().unwrap();
    let dir = write_skill(
        root.path(),
        CLEAN_FIXTURE,
        Some("#!/bin/sh\nexit 0\n"),
        None,
    );
    let conn = conn(root.path()).await;
    let hashes = crate::eval_integrity::grader_hashes(&dir).await.unwrap();
    do_harness_db::bless_grader_baseline(
        &conn,
        "drift-demo",
        &hashes.walkthrough_sha,
        &hashes.specs_sha,
        "reviewer@example.com",
        None,
    )
    .await
    .unwrap();
    let before = analyze_skill(root.path(), &dir, &conn).await.unwrap();
    assert!(
        !codes(&before.findings).contains(&"grader_identity_drift"),
        "identity matches right after bless: {:?}",
        codes(&before.findings)
    );
    std::fs::write(dir.join("evals/walkthrough.sh"), "#!/bin/sh\nexit 1\n").unwrap();
    let after = analyze_skill(root.path(), &dir, &conn).await.unwrap();
    assert!(codes(&after.findings).contains(&"grader_identity_drift"));
    assert!(!codes(&after.findings).contains(&"unblessed_grader"));
    // Idempotence: a second read-only pass reports the identical findings.
    let again = analyze_skill(root.path(), &dir, &conn).await.unwrap();
    assert_eq!(after.findings, again.findings);
}

#[tokio::test(flavor = "current_thread")]
async fn missing_and_unparsable_fixtures_are_reported_not_raised() {
    let root = tempfile::tempdir().unwrap();
    let conn = conn(root.path()).await;
    let no_evals = {
        let dir = root.path().join(".agents/skills/empty");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("SKILL.md"),
            "---\nname: empty\nlicense: Apache-2.0\n---\n",
        )
        .unwrap();
        dir
    };
    let drift = analyze_skill(root.path(), &no_evals, &conn).await.unwrap();
    assert!(codes(&drift.findings).contains(&"no_evals"));

    let broken = write_skill(root.path(), "{ not json", None, None);
    let drift = analyze_skill(root.path(), &broken, &conn).await.unwrap();
    assert!(codes(&drift.findings).contains(&"invalid_fixture"));
}

#[tokio::test(flavor = "current_thread")]
async fn json_report_shape_is_stable() {
    let root = tempfile::tempdir().unwrap();
    let dir = write_skill(
        root.path(),
        r#"{"skill_name":"drift-demo","evals":[
            {"id":1,"prompt":"a","expected_output":"a","files":[],
             "assertions":["contains:x|a"]},
            {"id":1,"prompt":"b","expected_output":"b","files":[],
             "assertions":["contains:x|b"]}]}"#,
        None,
        None,
    );
    let drift = analyze_skill(root.path(), &dir, &conn(root.path()).await)
        .await
        .unwrap();
    let report = super::DriftReport {
        skills: vec![super::SkillReport {
            skill: "drift-demo".to_owned(),
            findings: drift.findings,
        }],
    };
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["skills"][0]["skill"], "drift-demo");
    let finding = &json["skills"][0]["findings"][0];
    assert!(finding["code"].is_string());
    assert!(finding["detail"].is_string());
    let codes: Vec<&str> = json["skills"][0]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, vec!["duplicate_case_id", "unblessed_grader"]);
}
