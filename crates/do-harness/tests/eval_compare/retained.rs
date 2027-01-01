//! Offline controller observations, outside both archived revisions.
use super::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn digest(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

pub(super) fn fixture(root: &Path) -> Value {
    product(root);
    let marker = root.join("unexpected");
    fs::write(
        root.join("evals/walkthrough.sh"),
        format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    )
    .unwrap();
    commit(root, "reviewed");
    let mut suite: Value = serde_json::from_str(GUIDANCE_EVALS).unwrap();
    suite["evals"][0]["assertions"] =
        json!(["absent:generated/alpha.txt", "cli:version:contains:ignored"]);
    fs::write(root.join("evals/evals.json"), suite.to_string()).unwrap();
    commit(root, "change only assertions");

    let inventory = compare(root);
    assert_eq!(inventory["verdict"], "inconclusive");
    let skill = &inventory["skills"][0];
    let policy = digest(
        r#"{"version":1,"level":"trusted-local","executor":"local-bash","network":"inherited","credentials":[],"inputs":{"version":0,"source":"none","declared":0}}"#,
    );
    json!(["base", "head"].map(|side| json!({
        "skill":"product", "origin":"root", "revision":inventory[side]["sha"],
        "subject_sha256":skill[format!("{side}_subject_sha256")],
        "walkthrough_sha256":skill[format!("{side}_walkthrough_sha256")],
        "case_set_sha256":skill[format!("{side}_case_set_sha256")],
        "harness_version":env!("CARGO_PKG_VERSION"), "policy_digest":policy,
        "executor":"deterministic", "arm":"with_skill", "trial":1,
        "status":"ok", "cases":[1,2], "paths":[
            {"path_sha256":digest("generated/alpha.txt"), "present":true},
            {"path_sha256":digest("generated/beta.txt"), "present":true}
        ]
    })))
}

pub(super) fn replay(root: &Path, trials: &Value) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("observations.json");
    fs::write(&file, trials.to_string()).unwrap();
    let (code, stdout, stderr) = run_cmd(
        harness(root)
            .env("DO_HARNESS_EVAL_REPLAY", &file)
            .env("TMPDIR", dir.path())
            .args([
                "eval",
                "--root-skill",
                "--compare-revisions",
                "--compare-base",
                "HEAD~1",
                "--format",
                "json",
            ]),
    );
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!root.join("unexpected").exists());
    assert!(!root.join(".do-harness/agent_state.db").exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(file).unwrap(), trials.to_string());
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["schema"], 2);
    for side in ["base", "head"] {
        assert_eq!(report["skills"][0][format!("{side}_attempts")], 0);
    }
    report
}

#[test]
fn both_sides_use_only_reviewed_assertions_without_launching() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut trials = fixture(root);
    let report = replay(root, &trials);
    assert_eq!(report["status"], "compared", "{report}");
    assert_eq!(report["verdict"], "pass");
    assert_eq!(report["skills"][0]["frozen_case_set"], false);
    trials[1]["paths"][0]["present"] = false.into();
    trials[1]["cases"] = json!([1]);
    let partial = replay(root, &trials);
    assert_eq!(partial["status"], "inconclusive");
    assert_eq!(partial["verdict"], "regression");
    assert_eq!(partial["transitions"][0]["verdict"], "regression");
    assert!(
        partial["inconclusive_reasons"]
            .to_string()
            .contains("missing retained case")
    );
}

#[test]
fn incomplete_or_incompatible_observations_cannot_pass() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let trials = fixture(root);
    for (field, value, reason) in [
        ("status", Value::Null, "missing executor status"),
        ("status", json!("interrupted"), "interrupted"),
        ("cases", json!([1, 1, 2]), "duplicate retained case"),
        ("arm", json!("without_skill"), "variant"),
        ("trial", json!(2), "trial"),
        ("policy_digest", json!("other"), "policy"),
        ("subject_sha256", json!("other"), "subject"),
        ("paths", json!([]), "missing required path"),
        (
            "paths",
            json!([{"path_sha256":digest("generated/alpha.txt"),"present":null}]),
            "redacted required path",
        ),
    ] {
        let mut bad = trials.clone();
        bad[1][field] = value;
        let report = replay(root, &bad);
        assert_eq!(report["verdict"], "inconclusive", "{report}");
        assert!(
            report["inconclusive_reasons"].to_string().contains(reason),
            "{report}"
        );
    }
    let duplicate = replay(root, &json!([trials[0], trials[1], trials[1]]));
    assert!(
        duplicate["inconclusive_reasons"]
            .to_string()
            .contains("duplicate retained trial")
    );
}
