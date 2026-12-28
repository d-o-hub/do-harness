//! Unit tests for the `do-harness eval` runner (`eval.rs`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::*;
use crate::report::Format;

pub(super) const VALID_SKILL_MD: &str = "---\nname: test-skill\ndescription: A fixture skill used by the eval-runner tests.\nlicense: MIT\n---\n\n# Test Skill\n";

fn gate_script_path() -> PathBuf {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    repo_root.join(".agents/skills/skill-creator/scripts/quick_validate.py")
}

pub(super) fn fixture_root(skill_md: &str, evals: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let skills_root = dir.path().join(".agents/skills");
    let scripts = skills_root.join("skill-creator/scripts");
    fs::create_dir_all(&scripts).unwrap();
    fs::copy(gate_script_path(), scripts.join("quick_validate.py")).unwrap();
    let skill_dir = skills_root.join("test-skill");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(skill_dir.join("SKILL.md"), skill_md).unwrap();
    if let Some(json) = evals {
        fs::create_dir_all(skill_dir.join("evals")).unwrap();
        fs::write(skill_dir.join("evals/evals.json"), json).unwrap();
    }
    dir
}

async fn persisted(dir: &Path) -> Vec<do_harness_types::SkillEval> {
    let conn = do_harness_db::connect_and_migrate(dir).await.unwrap();
    do_harness_db::list_skill_evals(&conn, "test-skill")
        .await
        .unwrap()
}

pub(super) fn single_case_json(assertions: &[&str]) -> String {
    let list: Vec<String> = assertions.iter().map(|a| format!("\"{a}\"")).collect();
    format!(
        r#"{{
          "skill_name": "test-skill",
          "evals": [
            {{
              "id": 1,
              "prompt": "prompt one",
              "expected_output": "out one",
              "files": [],
              "assertions": [{}]
            }}
          ]
        }}"#,
        list.join(", ")
    )
}

async fn eval_run(dir: &Path, skill: Option<&str>, bless: bool) -> Result<()> {
    run_eval(
        dir,
        super::EvalOpts {
            skill,
            bless,
            list_skills: false,
            fail_fast: false,
            dry_run: false,
            format: Format::Text,
            approver: Some("test-approver"),
            no_lift: true,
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

pub(super) async fn eval_run_strict(dir: &Path) -> Result<()> {
    run_eval(
        dir,
        super::EvalOpts {
            skill: None,
            bless: false,
            list_skills: false,
            fail_fast: false,
            dry_run: false,
            format: Format::Text,
            approver: Some("test-approver"),
            no_lift: true,
            agent_cmd: None,
            agent_env: &[],
            agent_executor: None,
            agent_network: None,
            agent_timeout_secs: 600,
            strict_fixtures: true,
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
async fn exists_assertion_passes_and_persists_rich_data() {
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

    eval_run(dir.path(), None, false).await.unwrap();
    let rows = persisted(dir.path()).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].prompt.as_deref(), Some("prompt one"));
    assert_eq!(rows[0].expected_outcome.as_deref(), Some("out one"));
    assert_eq!(rows[0].pass_rate, Some(1.0));
}

#[tokio::test(flavor = "current_thread")]
async fn bless_then_drift_then_bar_miss() {
    let dir = fixture_root(VALID_SKILL_MD, Some(&single_case_json(&["exists:."])));
    let evals_path = dir
        .path()
        .join(".agents/skills/test-skill/evals/evals.json");

    eval_run(dir.path(), None, true).await.unwrap();
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    assert!(
        do_harness_db::get_grader_baseline(&conn, "test-skill")
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        do_harness_db::get_skill_bar(
            &conn,
            "test-skill",
            do_harness_types::EvalMode::Deterministic
        )
        .await
        .unwrap(),
        Some(0.95)
    );
    drop(conn);

    fs::write(
        &evals_path,
        fs::read_to_string(&evals_path).unwrap().replace('1', "9"),
    )
    .unwrap();
    let err = eval_run(dir.path(), None, false).await.unwrap_err();
    assert!(err.to_string().contains("test-skill"), "{err:#}");

    fs::write(&evals_path, single_case_json(&["exists:."])).unwrap();
    eval_run(dir.path(), None, true).await.unwrap();
    let degraded = single_case_json(&[
        "exists:.",
        "contains:.agents/skills/test-skill/SKILL.md|absent-needle",
    ]);
    fs::write(&evals_path, degraded).unwrap();
    let err = eval_run(dir.path(), None, false).await.unwrap_err();
    assert!(err.to_string().contains("test-skill"), "{err:#}");
}

#[tokio::test(flavor = "current_thread")]
async fn contains_assertion_passes() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:.agents/skills/test-skill/report.md",
            "contains:.agents/skills/test-skill/report.md|Graded by assertions",
        ])),
    );
    fs::write(
        dir.path().join(".agents/skills/test-skill/report.md"),
        "Summary\nGraded by assertions, not JSON counting.\n",
    )
    .unwrap();

    eval_run(dir.path(), None, false).await.unwrap();
    let rows = persisted(dir.path()).await;
    assert_eq!(rows[0].pass_rate, Some(1.0));
}

#[tokio::test(flavor = "current_thread")]
async fn failing_db_assertion_drives_pass_rate_to_zero_and_fails_the_run() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "db:heuristics:skill_name=ghost-skill:min=1",
        ])),
    );

    let error = eval_run(dir.path(), Some("test-skill"), false)
        .await
        .expect_err("a fixture that passes nothing must fail the run");
    assert!(error.to_string().contains("test-skill"), "{error}");
    let rows = persisted(dir.path()).await;
    assert_eq!(rows[0].pass_rate, Some(0.0));
}

/// The runner grades `db:` assertions inside the hermetic sandbox, which never
/// mirrors the caller's `.do-harness` database: a row seeded into the caller's
/// workspace must NOT satisfy the assertion. Grading caller state would make a
/// fixture depend on whatever is already on the machine; the passing path is
/// covered where the database is real (the `eval_assert` grader tests grade a
/// seeded temp database directly).
#[tokio::test(flavor = "current_thread")]
async fn db_assertion_grades_the_sandbox_not_the_callers_database() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "db:heuristics:skill_name=ghost-skill:min=1",
        ])),
    );
    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    do_harness_db::insert_heuristic(
        &conn,
        &do_harness_db::NewHeuristic {
            skill_name: "ghost-skill",
            pattern: "residue in the caller's workspace, not the sandbox",
            description: None,
            source_trace_id: None,
        },
    )
    .await
    .unwrap();

    let error = eval_run(dir.path(), Some("test-skill"), false)
        .await
        .expect_err("a fixture that passes nothing must fail the run");
    assert!(error.to_string().contains("test-skill"), "{error}");
    let rows = persisted(dir.path()).await;
    assert_eq!(
        rows[0].pass_rate,
        Some(0.0),
        "the sandbox must not inherit the caller's database"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn unprefixed_assertions_are_documentation_excluded_from_pass_rate() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:.agents/skills/test-skill/readme.md",
            "Uses a typed Command struct",
            "Follows the self-correction protocol",
        ])),
    );
    fs::write(
        dir.path().join(".agents/skills/test-skill/readme.md"),
        "readme body\n",
    )
    .unwrap();

    eval_run(dir.path(), None, false).await.unwrap();
    let rows = persisted(dir.path()).await;
    assert_eq!(rows[0].pass_rate, Some(1.0));
}

#[tokio::test(flavor = "current_thread")]
async fn walkthrough_artifact_then_exists_passes() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:generated/summary.txt",
            "contains:generated/summary.txt|generated-by-walkthrough",
        ])),
    );
    fs::create_dir_all(dir.path().join(".agents/skills/test-skill/evals")).unwrap();
    let script = dir
        .path()
        .join(".agents/skills/test-skill/evals/walkthrough.sh");
    fs::write(
        &script,
        "#!/bin/sh\nmkdir -p \"$DO_HARNESS_ROOT/generated\"\n\
         echo \"generated-by-walkthrough\" > \"$DO_HARNESS_ROOT/generated/summary.txt\"\n\
         echo \"$DO_HARNESS_ROOT\" >> \"$DO_HARNESS_ROOT/generated/summary.txt\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }

    eval_run(dir.path(), None, false).await.unwrap();
    let rows = persisted(dir.path()).await;
    assert_eq!(rows[0].pass_rate, Some(1.0));
}

#[tokio::test(flavor = "current_thread")]
async fn failing_walkthrough_fails_all_graded_assertions() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&["exists:something.txt"])),
    );
    let script = dir
        .path()
        .join(".agents/skills/test-skill/evals/walkthrough.sh");
    fs::write(&script, "#!/bin/sh\nexit 7\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let error = eval_run(dir.path(), None, false)
        .await
        .expect_err("a failed walkthrough fails the run, not only its assertions");
    assert!(error.to_string().contains("test-skill"), "{error}");
    let rows = persisted(dir.path()).await;
    assert_eq!(rows[0].pass_rate, Some(0.0));
}

#[tokio::test(flavor = "current_thread")]
async fn skill_without_evals_skips_persistence() {
    let dir = fixture_root(VALID_SKILL_MD, None);
    eval_run(dir.path(), None, false).await.unwrap();
    assert_eq!(persisted(dir.path()).await.len(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn skill_failing_structure_gate_errors() {
    let md = "# No frontmatter here\n";
    let dir = fixture_root(md, None);
    let err = eval_run(dir.path(), None, false).await.unwrap_err();
    assert!(err.to_string().contains("test-skill"));
}

#[tokio::test(flavor = "current_thread")]
async fn missing_gate_script_is_not_a_structure_failure() {
    let dir = tempfile::tempdir().unwrap();
    // Directory name matches the frontmatter `name` so the stable identity
    // (#895) and the sandbox path agree.
    let skill_dir = dir.path().join(".agents/skills/test-skill");
    fs::create_dir_all(skill_dir.join("evals")).unwrap();
    fs::write(skill_dir.join("SKILL.md"), VALID_SKILL_MD).unwrap();
    fs::write(
        skill_dir.join("evals/evals.json"),
        single_case_json(&["exists:.agents/skills/test-skill/alpha.txt"]),
    )
    .unwrap();
    fs::write(skill_dir.join("alpha.txt"), "x").unwrap();

    eval_run(dir.path(), Some("test-skill"), false)
        .await
        .unwrap();

    let conn = do_harness_db::connect_and_migrate(dir.path())
        .await
        .unwrap();
    let rows = do_harness_db::list_skill_evals(&conn, "test-skill")
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].pass_rate, Some(1.0));
}

#[tokio::test(flavor = "current_thread")]
async fn unknown_skill_filter_errors() {
    let dir = fixture_root(VALID_SKILL_MD, None);
    let err = eval_run(dir.path(), Some("ghost"), false)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("skill 'ghost' not found"));
}

#[tokio::test(flavor = "current_thread")]
async fn failing_assertion_detail_is_carried_per_case() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:.",
            "contains:.agents/skills/test-skill/SKILL.md|absent-needle",
        ])),
    );
    let skill_dir = dir.path().join(".agents/skills/test-skill");
    let evals = grading::load_evals(&skill_dir).await.unwrap().unwrap();
    let walk = crate::eval_walk::WalkRun::absent();
    let outcome = grading::grade_skill(&evals, dir.path(), &walk)
        .await
        .unwrap();

    assert_eq!(outcome.cases.len(), 1);
    let case = &outcome.cases[0];
    assert_eq!(case.id, 1);
    assert_eq!(case.graded, 2);
    assert_eq!(case.passed, 1);
    let failed: Vec<_> = case.assertions.iter().filter(|a| !a.passed).collect();
    assert_eq!(failed.len(), 1);
    assert!(
        failed[0].spec.contains("absent-needle"),
        "{}",
        failed[0].spec
    );
    assert!(
        failed[0].reason.contains("absent-needle"),
        "{}",
        failed[0].reason
    );
}

#[tokio::test(flavor = "current_thread")]
async fn json_report_includes_case_and_assertion_detail() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&single_case_json(&[
            "exists:.",
            "contains:.agents/skills/test-skill/SKILL.md|absent-needle",
        ])),
    );
    let skill_dir = dir.path().join(".agents/skills/test-skill");
    let evals = grading::load_evals(&skill_dir).await.unwrap().unwrap();
    let walk = crate::eval_walk::WalkRun::absent();
    let outcome = grading::grade_skill(&evals, dir.path(), &walk)
        .await
        .unwrap();
    let report = grading::report_from_outcome("test-skill", "ok", outcome, 1, Vec::new());
    let json = super::render::report_json(
        "test-skill",
        &report,
        do_harness_types::EvalMode::Deterministic,
    );

    assert_eq!(json["cases"][0]["id"], 1);
    assert_eq!(json["cases"][0]["kind"], "explicit");
    assert_eq!(json["cases"][0]["dim"], "effectiveness");
    assert_eq!(json["cases"][0]["graded"], 2);
    assert_eq!(json["cases"][0]["passed"], 1);
    // The level is reported so a consumer never mistakes a run for contained
    // (#805); today the harness implements exactly one.
    assert_eq!(json["isolation_level"], "trusted-local");
    assert_eq!(json["cases"][0]["assertions"][1]["passed"], false);
    let reason = json["cases"][0]["assertions"][1]["reason"]
        .as_str()
        .unwrap();
    assert!(reason.contains("absent-needle"), "{reason}");
}

mod fail_closed;
mod issue_383;
mod issue_419;
mod lift;
