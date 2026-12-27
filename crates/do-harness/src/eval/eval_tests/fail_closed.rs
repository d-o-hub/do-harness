//! Fail-closed evidence tests for the eval runner (#806).
//!
//! A blessed floor is a gate: once it exists, an unmeasured or contaminated
//! lift must fail the run rather than pass by omission, `--no-lift` must not be
//! an escape hatch, and blessing must refuse runs that graded nothing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

async fn eval_run(dir: &Path, bless: bool, no_lift: bool) -> Result<()> {
    run_eval(
        dir,
        EvalOpts {
            skill: None,
            bless,
            list_skills: false,
            fail_fast: false,
            dry_run: false,
            format: Format::Text,
            approver: Some("test-approver"),
            no_lift,
            agent_cmd: None,
            agent_env: &[],
            agent_executor: None,
            agent_network: None,
            agent_timeout_secs: 600,
            strict_fixtures: false,
            trials: 1,
            drift: false,
            plan: None,
            history: None,
            compare: None,
            root_selection: crate::eval::RootSelection::NestedOnly,
            agent_model: None,
        },
    )
    .await
}

#[tokio::test(flavor = "current_thread")]
async fn required_lift_floor_rejects_the_no_lift_opt_out() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "contains:.agents/skills/test-skill/SKILL.md|fixture skill",
        ])),
    );

    eval_run(dir.path(), true, false).await.unwrap();
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let floor = do_harness_db::get_lift_floor(
        &conn,
        "test-skill",
        do_harness_types::EvalMode::Deterministic,
    )
    .await
    .unwrap()
    .expect("bless must derive a lift floor from the measured lift");
    drop(conn);
    assert!(
        floor > 0.0,
        "the fixture is guidance-dependent, so the floor must be positive, got {floor}"
    );

    let error = eval_run(dir.path(), false, true)
        .await
        .expect_err("--no-lift must not pass a required lift floor")
        .to_string();
    assert!(error.contains("test-skill"), "{error}");
}

#[tokio::test(flavor = "current_thread")]
async fn pass_rate_floor_requires_graded_evidence() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:.agents/skills/test-skill/artifact.md",
        ])),
    );
    fs::write(
        dir.path().join(".agents/skills/test-skill/artifact.md"),
        "# artifact\n",
    )
    .unwrap();
    eval_run(dir.path(), true, false).await.unwrap();

    // A documentation-only assertion grades nothing, so there is no pass rate
    // to compare: the blessed bar must fail closed instead of passing by
    // omission.
    fs::write(
        dir.path()
            .join(".agents/skills/test-skill/evals/evals.json"),
        single_case_json(&["this is a human note"]),
    )
    .unwrap();

    let error = eval_run(dir.path(), false, false)
        .await
        .expect_err("a blessed bar without graded evidence must fail")
        .to_string();
    assert!(error.contains("test-skill"), "{error}");
}

#[tokio::test(flavor = "current_thread")]
async fn bless_refuses_zero_graded_evidence() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&["this is a human note"])),
    );

    let error = eval_run(dir.path(), true, true)
        .await
        .expect_err("blessing a run that graded nothing must fail")
        .to_string();
    assert!(error.contains("no graded assertions"), "{error}");

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    assert!(
        do_harness_db::get_grader_baseline(&conn, "test-skill")
            .await
            .unwrap()
            .is_none(),
        "a refused bless must not write a grader baseline"
    );
    assert!(
        do_harness_db::get_skill_bar(
            &conn,
            "test-skill",
            do_harness_types::EvalMode::Deterministic
        )
        .await
        .unwrap()
        .is_none(),
        "a refused bless must not write a pass-rate floor"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_zero_pass_run_is_red_without_a_blessed_floor() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:.agents/skills/test-skill/artifact.md",
        ])),
    );

    let error = eval_run(dir.path(), false, true)
        .await
        .expect_err("a fixture that passes none of its assertions must fail the run")
        .to_string();

    assert!(error.contains("test-skill"), "{error}");
}

#[tokio::test(flavor = "current_thread")]
async fn a_fully_green_run_is_still_green_without_a_blessed_floor() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:.agents/skills/test-skill/artifact.md",
        ])),
    );
    fs::write(
        dir.path().join(".agents/skills/test-skill/artifact.md"),
        "# artifact\n",
    )
    .unwrap();

    eval_run(dir.path(), false, true)
        .await
        .expect("a fully green run passes");
}

#[tokio::test(flavor = "current_thread")]
async fn a_fixture_that_grades_nothing_is_red_without_a_blessed_floor() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&["this is a human note"])),
    );

    let error = eval_run(dir.path(), false, true)
        .await
        .expect_err("a fixture that graded nothing must fail the run")
        .to_string();

    assert!(error.contains("test-skill"), "{error}");
}

#[tokio::test(flavor = "current_thread")]
async fn a_skill_without_evals_is_not_vacuous() {
    let dir = fixture_root(VALID_SKILL_MD, None);

    eval_run(dir.path(), false, true)
        .await
        .expect("a skill that ships no evals has no fixture to grade");
}
