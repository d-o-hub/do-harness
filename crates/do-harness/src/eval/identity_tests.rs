//! Tests for the eval comparison identity (#878).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use do_harness_types::EvalMode;

use crate::eval_integrity::GraderHashes;

use super::{IDENTITY_VERSION, NO_MODEL, UNDECLARED_MODEL, build, model_label, subject_digest};
use crate::eval::agent_isolation::Policy;
use crate::eval::grading::{FixtureInputs, empty_report};
use crate::eval::trials::TrialCounts;

/// A skill directory holding `SKILL.md` plus the given extra files.
fn skill_dir(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    dir
}

/// Report of a graded deterministic run under a trusted-local policy.
fn report(
    mode: EvalMode,
    trials: usize,
    model_credentials: &[String],
) -> crate::eval::grading::SkillReport {
    let mut report = empty_report();
    report.mode = mode;
    report.pass_rate = Some(0.5);
    report.graded = 4;
    report.passed = 2;
    report.trials = TrialCounts::new(trials);
    report.fixture_inputs = Some(FixtureInputs {
        version: 2,
        source: "declared",
        declared: 3,
    });
    report.isolation = Policy::trusted_local(model_credentials);
    report
}

fn graders() -> GraderHashes {
    GraderHashes {
        walkthrough_sha: "walk-sha".to_owned(),
        specs_sha: "specs-sha".to_owned(),
    }
}

#[test]
fn model_label_never_infers_from_the_command() {
    assert_eq!(model_label(EvalMode::Deterministic, Some("x")), NO_MODEL);
    assert_eq!(model_label(EvalMode::Deterministic, None), NO_MODEL);
    assert_eq!(model_label(EvalMode::Agent, Some("model-a")), "model-a");
    assert_eq!(
        model_label(EvalMode::Agent, None),
        UNDECLARED_MODEL,
        "an undeclared model is recorded as undeclared, never guessed"
    );
}

#[test]
fn identity_schema_version_is_pinned() {
    assert_eq!(
        IDENTITY_VERSION, 1,
        "bumping the identity schema must be a deliberate, reviewed change"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn identity_document_is_canonical_and_carries_no_raw_command() {
    let dir = skill_dir(&[("SKILL.md", "body\n")]);
    let credentials = vec!["ANTHROPIC_API_KEY".to_owned()];
    let identity = build(
        dir.path(),
        &graders(),
        &report(EvalMode::Agent, 3, &credentials),
        "model-a",
        "measured",
    )
    .await
    .unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&identity.json).unwrap();
    let keys: Vec<&str> = parsed
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec![
            "agent", "executor", "fixture", "grader", "harness", "mode", "protocol", "schema"
        ],
        "the document is written with sorted keys: {}",
        identity.json
    );
    assert!(
        identity.json.starts_with(r#"{"agent":{"model":"model-a"}"#),
        "{}",
        identity.json
    );
    assert!(
        identity.json.contains(r#""requested":"trusted-local""#)
            && identity.json.contains(r#""version":2"#),
        "{}",
        identity.json
    );
    assert!(
        identity.json.contains(r#""trials":3"#) && identity.json.contains(r#""lift":"measured""#),
        "{}",
        identity.json
    );
    assert!(
        !identity.json.contains("/home/") && !identity.json.contains("ANTHROPIC_API_KEY="),
        "no path and no credential value is recorded: {}",
        identity.json
    );
    assert_eq!(identity.digest, sha256_of(&identity.json));
}

#[tokio::test(flavor = "current_thread")]
async fn every_declared_input_moves_the_digest() {
    let dir = skill_dir(&[("SKILL.md", "body\n")]);
    let base = build(
        dir.path(),
        &graders(),
        &report(EvalMode::Agent, 3, &[]),
        "model-a",
        "measured",
    )
    .await
    .unwrap();

    let other_model = build(
        dir.path(),
        &graders(),
        &report(EvalMode::Agent, 3, &[]),
        "model-b",
        "measured",
    )
    .await
    .unwrap();
    assert_ne!(base.digest, other_model.digest, "a model change is visible");

    let other_trials = build(
        dir.path(),
        &graders(),
        &report(EvalMode::Agent, 2, &[]),
        "model-a",
        "measured",
    )
    .await
    .unwrap();
    assert_ne!(
        base.digest, other_trials.digest,
        "a trial-protocol change is visible"
    );

    let other_lift = build(
        dir.path(),
        &graders(),
        &report(EvalMode::Agent, 3, &[]),
        "model-a",
        "disabled",
    )
    .await
    .unwrap();
    assert_ne!(base.digest, other_lift.digest, "a lift change is visible");

    let other_graders = GraderHashes {
        walkthrough_sha: "walk-sha".to_owned(),
        specs_sha: "changed-specs".to_owned(),
    };
    let grader_change = build(
        dir.path(),
        &other_graders,
        &report(EvalMode::Agent, 3, &[]),
        "model-a",
        "measured",
    )
    .await
    .unwrap();
    assert_ne!(
        base.digest, grader_change.digest,
        "a grader change is visible"
    );

    let other_mode = build(
        dir.path(),
        &graders(),
        &report(EvalMode::Deterministic, 3, &[]),
        "model-a",
        "measured",
    )
    .await
    .unwrap();
    assert_ne!(base.digest, other_mode.digest, "a mode change is visible");
}

#[tokio::test(flavor = "current_thread")]
async fn a_skill_edit_moves_the_subject_but_not_the_identity() {
    let before = skill_dir(&[("SKILL.md", "body\n")]);
    let after = skill_dir(&[("SKILL.md", "body, edited\n")]);
    let first = build(
        before.path(),
        &graders(),
        &report(EvalMode::Deterministic, 1, &[]),
        NO_MODEL,
        "measured",
    )
    .await
    .unwrap();
    let second = build(
        after.path(),
        &graders(),
        &report(EvalMode::Deterministic, 1, &[]),
        NO_MODEL,
        "measured",
    )
    .await
    .unwrap();
    assert_eq!(
        first.digest, second.digest,
        "a guidance edit stays comparable with the run it changes"
    );
    assert_ne!(
        first.subject, second.subject,
        "the graded subject is tracked separately"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn subject_digest_tracks_guidance_content_only() {
    let first = skill_dir(&[
        ("SKILL.md", "---\nname: demo\n---\nBody.\n"),
        ("references/notes.md", "notes\n"),
    ]);
    let same = skill_dir(&[
        ("SKILL.md", "---\nname: demo\n---\nBody.\n"),
        ("references/notes.md", "notes\n"),
        ("evals/evals.json", "{\"evals\":[]}\n"),
    ]);
    let edited = skill_dir(&[
        ("SKILL.md", "---\nname: demo\n---\nBody edited.\n"),
        ("references/notes.md", "notes\n"),
    ]);
    let renamed = skill_dir(&[
        ("SKILL.md", "---\nname: demo\n---\nBody.\n"),
        ("references/renamed.md", "notes\n"),
    ]);
    let first = subject_digest(first.path()).await.unwrap();
    assert_eq!(first, subject_digest(same.path()).await.unwrap());
    assert_ne!(first, subject_digest(edited.path()).await.unwrap());
    assert_ne!(
        first,
        subject_digest(renamed.path()).await.unwrap(),
        "a renamed reference is a different guidance set"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn subject_digest_is_missing_skill_md_aware() {
    let empty = skill_dir(&[]);
    let missing = subject_digest(empty.path()).await.unwrap();
    let present = skill_dir(&[("SKILL.md", "")]);
    assert_ne!(
        missing,
        subject_digest(present.path()).await.unwrap(),
        "an absent SKILL.md is distinct from an empty one"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn subject_digest_refuses_an_oversized_guidance_file() {
    let dir = skill_dir(&[("SKILL.md", "x")]);
    let references = dir.path().join("references");
    std::fs::create_dir_all(&references).unwrap();
    std::fs::write(references.join("huge.md"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    let error = subject_digest(dir.path()).await.unwrap_err();
    assert!(
        error.to_string().contains("ceiling"),
        "the ceiling is named: {error}"
    );
}

/// SHA-256 of `text`, the digest the identity claims over its own document.
fn sha256_of(text: &str) -> String {
    super::sha256_hex(text.as_bytes())
}
