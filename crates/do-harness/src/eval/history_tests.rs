//! Tests for the read-only eval history and paired comparison (#878).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use do_harness_db::{EvalRunIdentity, RecordedRun};
use do_harness_types::{EvalMode, SkillEvalRun};

use super::{Exclusion, Verdict, build_report};

/// Identity document a comparable run records.
fn identity_json(model: &str, trials: u64, lift: &str) -> String {
    serde_json::json!({
        "schema": 1,
        "mode": "deterministic",
        "harness": {"version": "0.13.0"},
        "grader": {"walkthrough_sha": "walk", "specs_sha": "specs"},
        "fixture": {"version": 2, "source": "declared", "declared": 1},
        "executor": {
            "identity": "local-bash",
            "requested": "trusted-local",
            "effective": "trusted-local",
            "network": "inherited",
            "credentials": [],
            "policy_digest": "sha256:policy",
        },
        "agent": {"model": model},
        "protocol": {"trials": trials, "lift": lift},
    })
    .to_string()
}

/// One recorded run; `identity` is `None` for a legacy row.
fn run(
    id: i64,
    skill: &str,
    mode: EvalMode,
    pass_rate: Option<f64>,
    identity: Option<(&str, &str)>,
) -> RecordedRun {
    RecordedRun {
        run: SkillEvalRun {
            id,
            skill_name: skill.to_owned(),
            mode,
            graded: 10,
            passed: 5,
            pass_rate,
            without_pass_rate: Some(0.4),
            skill_words: Some(100),
            walk_secs: Some(1.0),
            ran_at: 1_700_000_000 + id,
        },
        identity: identity.map(|(digest, json)| EvalRunIdentity {
            version: 1,
            digest: digest.to_owned(),
            json: json.to_owned(),
            subject_digest: Some("subject".to_owned()),
        }),
    }
}

/// A pair a comparison can use: two runs sharing one identity.
fn identical_pair(pass_rates: (f64, f64)) -> Vec<RecordedRun> {
    let json = identity_json("model-a", 1, "measured");
    vec![
        run(
            1,
            "demo",
            EvalMode::Deterministic,
            Some(pass_rates.0),
            Some(("digest-a", &json)),
        ),
        run(
            2,
            "demo",
            EvalMode::Deterministic,
            Some(pass_rates.1),
            Some(("digest-a", &json)),
        ),
    ]
}

fn verdicts(runs: &[RecordedRun]) -> Vec<Verdict> {
    build_report(runs, true)
        .pairs
        .iter()
        .map(|pair| pair.verdict)
        .collect()
}

fn reasons(runs: &[RecordedRun]) -> Vec<Exclusion> {
    build_report(runs, true)
        .excluded
        .iter()
        .map(|entry| entry.reason)
        .collect()
}

#[test]
fn identical_identities_compare_in_both_directions() {
    assert_eq!(
        verdicts(&identical_pair((0.5, 0.9))),
        vec![Verdict::Improvement]
    );
    assert_eq!(
        verdicts(&identical_pair((0.9, 0.5))),
        vec![Verdict::Regression],
        "a regression is reported, not hidden"
    );
    assert_eq!(
        verdicts(&identical_pair((0.80, 0.82))),
        vec![Verdict::NoChange],
        "a move inside the bar tolerance is not a change"
    );
}

#[test]
fn a_changed_identity_is_excluded_and_named() {
    let base = identity_json("model-a", 1, "measured");
    let head = identity_json("model-b", 1, "measured");
    let runs = vec![
        run(
            1,
            "demo",
            EvalMode::Deterministic,
            Some(0.5),
            Some(("digest-a", &base)),
        ),
        run(
            2,
            "demo",
            EvalMode::Deterministic,
            Some(0.9),
            Some(("digest-b", &head)),
        ),
    ];
    let report = build_report(&runs, true);
    assert!(report.pairs.is_empty(), "incomparable runs are not a pair");
    assert_eq!(reasons(&runs), vec![Exclusion::IdentityChanged]);
    let detail = &report.excluded[0].detail;
    assert!(
        detail.contains("agent.model: \"model-a\" -> \"model-b\""),
        "the changed field is named: {detail}"
    );
}

#[test]
fn a_changed_executor_or_protocol_is_named_field_by_field() {
    let base = identity_json("model-a", 1, "measured");
    let mut head: serde_json::Value = serde_json::from_str(&base).unwrap();
    head["executor"]["identity"] = serde_json::json!("sha256:other");
    head["protocol"]["trials"] = serde_json::json!(3);
    let head = head.to_string();
    let runs = vec![
        run(
            1,
            "demo",
            EvalMode::Deterministic,
            Some(0.5),
            Some(("digest-a", &base)),
        ),
        run(
            2,
            "demo",
            EvalMode::Deterministic,
            Some(0.5),
            Some(("digest-b", &head)),
        ),
    ];
    let detail = &build_report(&runs, true).excluded[0].detail;
    assert!(detail.contains("executor.identity"), "{detail}");
    assert!(detail.contains("protocol.trials"), "{detail}");
}

#[test]
fn a_legacy_row_cannot_establish_equivalence() {
    let json = identity_json("model-a", 1, "measured");
    let legacy_candidate = vec![
        run(
            1,
            "demo",
            EvalMode::Deterministic,
            Some(0.5),
            Some(("digest-a", &json)),
        ),
        run(2, "demo", EvalMode::Deterministic, Some(0.5), None),
    ];
    assert_eq!(reasons(&legacy_candidate), vec![Exclusion::IdentityMissing]);
    assert!(build_report(&legacy_candidate, true).pairs.is_empty());

    let legacy_baseline = vec![
        run(1, "demo", EvalMode::Deterministic, Some(0.5), None),
        run(
            2,
            "demo",
            EvalMode::Deterministic,
            Some(0.9),
            Some(("digest-a", &json)),
        ),
    ];
    let report = build_report(&legacy_baseline, true);
    assert_eq!(reasons(&legacy_baseline), vec![Exclusion::IdentityMissing]);
    assert!(
        report.excluded[0]
            .detail
            .contains("predates comparison identities"),
        "the reason names the missing identity: {:?}",
        report.excluded[0]
    );
}

#[test]
fn a_single_run_has_no_baseline() {
    let json = identity_json("model-a", 1, "measured");
    let runs = vec![run(
        1,
        "demo",
        EvalMode::Deterministic,
        Some(0.5),
        Some(("digest-a", &json)),
    )];
    assert_eq!(reasons(&runs), vec![Exclusion::NoBaseline]);
}

#[test]
fn a_duplicated_identity_is_ambiguous_rather_than_averaged() {
    let json = identity_json("model-a", 1, "measured");
    let mut runs = identical_pair((0.5, 0.9));
    runs.insert(
        1,
        run(
            3,
            "demo",
            EvalMode::Deterministic,
            Some(0.6),
            Some(("digest-a", &json)),
        ),
    );
    assert_eq!(reasons(&runs), vec![Exclusion::AmbiguousBaseline]);
}

#[test]
fn a_contaminated_baseline_cannot_produce_a_recommendation() {
    let json = identity_json("model-a", 1, "measured");
    let mut runs = identical_pair((0.5, 0.9));
    runs[0].run.without_pass_rate = None;
    assert_eq!(reasons(&runs), vec![Exclusion::InsufficientEvidence]);
    let detail = &build_report(&runs, true).excluded[0].detail;
    assert!(detail.contains("no baseline rate"), "{detail}");
    assert!(build_report(&runs, true).pairs.is_empty(), "{json}");
}

#[test]
fn a_vacuous_run_cannot_produce_a_recommendation() {
    let mut runs = identical_pair((0.5, 0.9));
    runs[1].run.graded = 0;
    runs[1].run.pass_rate = None;
    assert_eq!(reasons(&runs), vec![Exclusion::InsufficientEvidence]);
}

#[test]
fn a_single_agent_trial_is_not_a_sample() {
    let json = identity_json("model-a", 1, "measured");
    let runs = vec![
        run(
            1,
            "demo",
            EvalMode::Agent,
            Some(0.5),
            Some(("digest-a", &json)),
        ),
        run(
            2,
            "demo",
            EvalMode::Agent,
            Some(0.9),
            Some(("digest-a", &json)),
        ),
    ];
    assert_eq!(reasons(&runs), vec![Exclusion::InsufficientEvidence]);
    let two = identity_json("model-a", 2, "measured");
    let runs = vec![
        run(
            1,
            "demo",
            EvalMode::Agent,
            Some(0.5),
            Some(("digest-a", &two)),
        ),
        run(
            2,
            "demo",
            EvalMode::Agent,
            Some(0.9),
            Some(("digest-a", &two)),
        ),
    ];
    assert_eq!(verdicts(&runs), vec![Verdict::Improvement]);
}

#[test]
fn a_newer_identity_schema_is_reported_not_compared() {
    let json = identity_json("model-a", 1, "measured");
    let mut runs = identical_pair((0.5, 0.9));
    runs[1].identity.as_mut().unwrap().version = 2;
    assert_eq!(reasons(&runs), vec![Exclusion::UnsupportedIdentityVersion]);
    assert_eq!(runs[0].identity.as_ref().unwrap().version, 1, "{json}");
}

#[test]
fn the_subject_change_is_reported_without_breaking_the_pair() {
    let mut runs = identical_pair((0.5, 0.9));
    runs[1].identity.as_mut().unwrap().subject_digest = Some("edited".to_owned());
    let report = build_report(&runs, true);
    assert_eq!(report.pairs.len(), 1);
    assert!(
        report.pairs[0].subject_changed,
        "a guidance edit is visible on a comparable pair"
    );
}

#[test]
fn skills_and_modes_are_paired_separately() {
    let json = identity_json("model-a", 1, "measured");
    let agent_json = identity_json("model-a", 2, "measured");
    let runs = vec![
        run(
            1,
            "a",
            EvalMode::Deterministic,
            Some(0.5),
            Some(("digest-a", &json)),
        ),
        run(
            2,
            "a",
            EvalMode::Deterministic,
            Some(0.9),
            Some(("digest-a", &json)),
        ),
        run(
            1,
            "a",
            EvalMode::Agent,
            Some(0.4),
            Some(("digest-a", &agent_json)),
        ),
        run(
            2,
            "a",
            EvalMode::Agent,
            Some(0.4),
            Some(("digest-a", &agent_json)),
        ),
        run(
            1,
            "b",
            EvalMode::Deterministic,
            Some(0.7),
            Some(("digest-a", &json)),
        ),
    ];
    let report = build_report(&runs, true);
    assert_eq!(report.pairs.len(), 2, "one pair per skill and mode");
    assert_eq!(report.excluded.len(), 1, "skill b has a single run");
    assert_eq!(report.counts.runs, 5);
}

#[test]
fn the_report_is_byte_identical_across_runs() {
    let runs = identical_pair((0.5, 0.9));
    let first = serde_json::to_string(&build_report(&runs, true)).unwrap();
    let second = serde_json::to_string(&build_report(&runs, true)).unwrap();
    assert_eq!(first, second);
    assert!(first.contains(r#""verdict":"improvement""#), "{first}");
}

#[test]
fn history_without_compare_only_lists_runs() {
    let runs = identical_pair((0.5, 0.9));
    let report = build_report(&runs, false);
    assert_eq!(report.counts.runs, 2);
    assert!(report.pairs.is_empty());
    assert!(report.excluded.is_empty());
    assert_eq!(report.status, "reported");
}

#[test]
fn an_empty_history_reports_empty() {
    let report = build_report(&[], true);
    assert_eq!(report.status, "empty");
    assert_eq!(report.counts.runs, 0);
}
