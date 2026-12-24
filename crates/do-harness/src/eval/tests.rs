#![cfg(test)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

use super::gate::{GateVerdict, run_structure_gate};
use super::grading::{EvalCase, SkillEvals, grade_skill};
use super::orchestrator::discover_skills;
use crate::eval_sandbox::{InputPolicy, is_cache_entry, referenced_paths};
use crate::eval_walk::WalkRun;

/// `discover_skills` returns only directories with a `SKILL.md`, sorted.
#[test]
fn discover_skills_filters_and_sorts_by_skill_md() {
    let dir = tempfile::tempdir().unwrap();
    let skills = dir.path().join("skills");
    for name in ["zeta", "alpha"] {
        fs::create_dir_all(skills.join(name)).unwrap();
        fs::write(skills.join(name).join("SKILL.md"), "# skill").unwrap();
    }
    fs::create_dir_all(skills.join("bare")).unwrap();
    fs::write(skills.join("note.txt"), "not a dir").unwrap();

    let found = discover_skills(&skills).unwrap();
    let names: Vec<String> = found
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["alpha", "zeta"]);
}

/// A root that cannot be read fails with the path, instead of reporting an
/// empty inventory that reads like a clean suite.
#[test]
fn discover_skills_reports_an_unreadable_root_with_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-skills");

    let error = discover_skills(&missing).expect_err("a missing root is not an empty inventory");
    let message = error.to_string();
    assert!(message.contains("no-such-skills"), "{message}");
}

/// A readable directory with no skill in it is an empty inventory, which the
/// listing contract reports and the suite gate refuses separately.
#[test]
fn discover_skills_returns_empty_for_a_readable_directory_without_skills() {
    let dir = tempfile::tempdir().unwrap();
    let skills = dir.path().join("skills");
    fs::create_dir_all(skills.join("bare")).unwrap();

    assert_eq!(discover_skills(&skills).unwrap(), Vec::<PathBuf>::new());
}

/// A missing gate script yields an `Unavailable` verdict, not a skill defect.
#[test]
fn run_structure_gate_is_unavailable_when_script_missing() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does_not_exist.py");
    let (verdict, message) = run_structure_gate(dir.path(), &missing);
    assert_eq!(verdict, GateVerdict::Unavailable);
    assert!(message.contains("not found"));
}

/// `strip_guidance` must make the payload observably absent, and
/// `guidance_present` must report it back the moment anything restores it.
///
/// The without-skill baseline is only meaningful while the guidance is gone; a
/// walkthrough that re-scaffolds `SKILL.md` (e.g. via `do-harness init`) would
/// otherwise produce a baseline that grades a copy of the guidance and reports
/// a false `+0.00` lift.
#[test]
fn strip_guidance_is_observable_and_detects_regeneration() {
    let real = tempfile::tempdir().unwrap();
    let skill = real.path().join(".agents/skills/demo");
    fs::create_dir_all(skill.join("references")).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: demo\n---\nbody\n").unwrap();
    fs::write(skill.join("references/notes.md"), "notes\n").unwrap();

    let sandbox =
        crate::eval_sandbox::Sandbox::for_skill(real.path(), &skill, "demo", &InputPolicy::Derived)
            .unwrap();
    assert!(sandbox.guidance_present("demo"));

    sandbox.strip_guidance("demo").unwrap();
    assert!(
        !sandbox.guidance_present("demo"),
        "stripped guidance must read as absent"
    );

    // Simulate an executor regenerating the payload mid-baseline.
    let regenerated = sandbox.root().join(".agents/skills/demo/SKILL.md");
    fs::write(&regenerated, "---\nname: demo\n---\nbody\n").unwrap();
    assert!(
        sandbox.guidance_present("demo"),
        "regenerated guidance must be detected"
    );
}

/// Only concrete repo paths a skill names are mirrored; bare tree prefixes are
/// ignored, because a whole-tree copy is the difference between a sandbox that
/// costs kilobytes and one that costs hundreds of kilobytes per eval case.
/// `integrations/<pkg>` is the one deliberate widening: a package dir is a
/// self-contained tool closure a named repo script reads.
#[test]
fn referenced_paths_selects_concrete_files_only() {
    let dir = tempfile::tempdir().unwrap();
    let skill = dir.path().join("demo");
    fs::create_dir_all(skill.join("evals")).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "Run `bash scripts/publish-npm.sh --dist dist` and read docs/releasing.md.\n\
         The wrapper lives in integrations/npm/platforms/linux-x64/package.json.\n\
         Prose may mention crates/do-harness/src/lib.rs without needing it mirrored.\n\
         See integrations/, scripts/, and crates/ generally.\n",
    )
    .unwrap();
    // A crate file named by the fixture itself is mirrored; a prose mention in
    // SKILL.md is not, so a visible crates/ tree never enters a sandbox whose
    // fixture runs `init` (where non-hidden entries flip language detection).
    fs::write(
        skill.join("evals/walkthrough.sh"),
        "cat crates/guardian-proxy/src/server.rs\n",
    )
    .unwrap();
    let found = referenced_paths(&skill);
    assert!(
        found.contains(&"scripts/publish-npm.sh".to_owned()),
        "{found:?}"
    );
    assert!(found.contains(&"docs/releasing.md".to_owned()), "{found:?}");
    // The package root, not the leaf file: the script reads sibling files.
    assert!(found.contains(&"integrations/npm".to_owned()), "{found:?}");
    assert!(
        !found.contains(&"integrations/npm/platforms/linux-x64/package.json".to_owned()),
        "{found:?}"
    );
    // A crate file a fixture names is mirrored so a source-contract fixture
    // can read it; a prose-only mention must not drag a crates/ tree in.
    assert!(
        found.contains(&"crates/guardian-proxy/src/server.rs".to_owned()),
        "{found:?}"
    );
    assert!(
        !found.contains(&"crates/do-harness/src/lib.rs".to_owned()),
        "{found:?}"
    );
    // Bare prefixes must not be mirrored.
    assert!(!found.contains(&"scripts".to_owned()), "{found:?}");
    assert!(!found.contains(&"integrations".to_owned()), "{found:?}");
    assert!(!found.contains(&"crates".to_owned()), "{found:?}");
}

/// A `.github/` path a skill names is mirrored as that exact file. The release
/// workflow carries the publish job's OIDC permissions, so a skill whose guard
/// validates that job needs the real file in its sandbox — and a dot-prefixed
/// path cannot flip `init::detect` the way a visible tree root would.
#[test]
fn referenced_paths_mirrors_named_github_file() {
    let dir = tempfile::tempdir().unwrap();
    let skill = dir.path().join("demo");
    fs::create_dir_all(skill.join("evals")).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "The publish job lives in .github/workflows/release.yml and holds id-token: write.\n\
         Bare .github/workflows/ names no concrete artifact.\n",
    )
    .unwrap();
    let found = referenced_paths(&skill);
    assert!(
        found.contains(&".github/workflows/release.yml".to_owned()),
        "{found:?}"
    );
    // A token with anything below the prefix names a concrete path, so a
    // directory-shaped token mirrors that directory. Harmless here: the entry
    // is dot-prefixed, so it cannot influence `init`'s language detection the
    // way a visible tree root would.
    assert!(
        found
            .iter()
            .all(|p| p.starts_with(".github/") || p.starts_with("scripts")),
        "unexpected mirror outside the named trees: {found:?}"
    );
}

/// A skill that names no repo paths mirrors none, so its sandbox stays free of
/// the non-hidden entries that would flip `init`'s language detection.
#[test]
fn referenced_paths_is_empty_for_a_self_contained_skill() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("evals")).unwrap();
    fs::write(dir.path().join("SKILL.md"), "No repo paths named here.\n").unwrap();
    assert_eq!(referenced_paths(dir.path()).len(), 0);
}

/// Regenerable bytecode caches must not be mirrored into a sandbox: they are
/// interpreter-specific, cannot exist in a committed tree, and would otherwise
/// be copied into every sandbox (one per case in agent mode).
#[test]
fn sandbox_copy_skips_bytecode_caches() {
    let real = tempfile::tempdir().unwrap();
    let skill = real.path().join(".agents/skills/demo");
    fs::create_dir_all(skill.join("scripts/__pycache__")).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
    fs::write(skill.join("scripts/run.py"), "print('ok')\n").unwrap();
    fs::write(
        skill.join("scripts/__pycache__/run.cpython-313.pyc"),
        "bytecode",
    )
    .unwrap();

    let sandbox =
        crate::eval_sandbox::Sandbox::for_skill(real.path(), &skill, "demo", &InputPolicy::Derived)
            .unwrap();
    let copied = sandbox.root().join(".agents/skills/demo/scripts");
    assert!(
        copied.join("run.py").is_file(),
        "real sources must still be mirrored"
    );
    assert!(
        !copied.join("__pycache__").exists(),
        "bytecode cache must not be mirrored"
    );
}

/// The cache predicate matches directories and single files, and leaves
/// ordinary sources alone.
#[test]
fn cache_predicate_matches_only_generated_bytecode() {
    use std::ffi::OsStr;
    for name in ["__pycache__", "mod.pyc", "mod.pyo"] {
        assert!(is_cache_entry(OsStr::new(name)), "{name}");
    }
    for name in ["run.py", "scripts", "quick_validate.py"] {
        assert!(!is_cache_entry(OsStr::new(name)), "{name}");
    }
}

/// Documentation assertions (no reserved prefix) are never graded.
#[tokio::test(flavor = "current_thread")]
async fn documentation_only_assertions_are_not_graded() {
    let evals = SkillEvals {
        skill_name: "s".into(),
        version: None,
        fixture_version: 1,
        agent_inputs: Vec::new(),
        evals: vec![EvalCase {
            id: 1,
            prompt: "run it".into(),
            expected_output: "done".into(),
            files: vec![],
            assertions: vec!["this is a human note".to_owned()],
            dim: do_harness_types::EvalDim::default(),
            kind: super::fixture::EvalKind::default(),
            optional_assertions: Vec::new(),
        }],
    };
    let dir = tempfile::tempdir().unwrap();
    let walk = WalkRun::absent();

    let outcome = grade_skill(&evals, dir.path(), &walk).await.unwrap();

    assert_eq!(outcome.graded, 0);
    assert_eq!(outcome.passed, 0);
    assert_eq!(outcome.pass_rate, None);
    assert_eq!(outcome.prompt, None);
}

/// Top-level `version` and `category` in `SKILL.md` are accepted by the structure gate.
#[test]
fn structure_gate_accepts_top_level_version_and_category() {
    let dir = tempfile::tempdir().unwrap();
    let skill_dir = dir.path().join("codacy");
    fs::create_dir_all(&skill_dir).unwrap();
    let frontmatter = "\
---
name: codacy
version: 1.1.0
description: Orchestrate static analysis using Codacy.
category: quality
allowed-tools: Bash Read
license: MIT
---
# codacy
";
    fs::write(skill_dir.join("SKILL.md"), frontmatter).unwrap();
    let gate_script = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.agents/skills/skill-creator/scripts/quick_validate.py");
    assert!(
        gate_script.is_file(),
        "missing validator: {}",
        gate_script.display()
    );
    let (verdict, message) = run_structure_gate(&skill_dir, &gate_script);
    assert_eq!(verdict, GateVerdict::Pass, "gate should pass: {message}");
}

/// An unexpected frontmatter key fails the structure gate and names the `metadata:` remedy.
#[test]
fn structure_gate_error_remedy_suggests_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let skill_dir = dir.path().join("invalid-key-skill");
    fs::create_dir_all(&skill_dir).unwrap();
    let frontmatter = "\
---
name: invalid-key-skill
description: A test skill with an unknown key.
license: MIT
custom_unknown_key: true
---
# invalid
";
    fs::write(skill_dir.join("SKILL.md"), frontmatter).unwrap();
    let gate_script = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.agents/skills/skill-creator/scripts/quick_validate.py");
    assert!(
        gate_script.is_file(),
        "missing validator: {}",
        gate_script.display()
    );
    let (verdict, message) = run_structure_gate(&skill_dir, &gate_script);
    assert_eq!(verdict, GateVerdict::Fail);
    assert!(
        message.contains("metadata:"),
        "diagnostic must suggest putting custom keys under metadata: {message}"
    );
}

/// `SkillEvals` accepts a top-level `version` in `evals/evals.json`.
#[test]
fn evals_schema_accepts_top_level_version() {
    let json = r#"{
      "skill_name": "codacy",
      "version": "1.1.0",
      "evals": []
    }"#;
    let parsed: SkillEvals = serde_json::from_str(json).expect("parse evals with version");
    assert_eq!(parsed.skill_name, "codacy");
    assert_eq!(
        parsed.version,
        Some(serde_json::Value::String("1.1.0".into()))
    );

    let json_number = r#"{
      "skill_name": "codacy",
      "version": 1,
      "evals": []
    }"#;
    let parsed_num: SkillEvals =
        serde_json::from_str(json_number).expect("parse evals with numeric version");
    assert_eq!(parsed_num.version, Some(serde_json::json!(1)));
}

/// The grader's own inputs must not exist in the workspace an agent searches.
///
/// Reading `evals/` answers the task: the assertions name the expected outcome,
/// and the walkthrough script spells out the solution. Grading and the
/// walkthrough run against the real skill directory, so the mirrored copy was
/// never needed and was pure exposure (#805).
#[test]
fn grader_inputs_never_enter_the_agent_workspace() {
    let real = tempfile::tempdir().unwrap();
    let skill = real.path().join(".agents/skills/demo");
    fs::create_dir_all(skill.join("evals")).unwrap();
    fs::create_dir_all(skill.join("scripts")).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: demo\n---\nbody\n").unwrap();
    fs::write(
        skill.join("evals/evals.json"),
        r#"{"evals":[{"id":"c1","assert":{"output":"expected-answer"}}]}"#,
    )
    .unwrap();
    fs::write(skill.join("evals/walkthrough.sh"), "#!/bin/sh\nexit 0\n").unwrap();
    fs::write(skill.join("scripts/helper.sh"), "#!/bin/sh\nexit 0\n").unwrap();

    let sandbox =
        crate::eval_sandbox::Sandbox::for_skill(real.path(), &skill, "demo", &InputPolicy::Derived)
            .unwrap();
    let mirrored = sandbox.root().join(".agents/skills/demo");

    assert!(
        mirrored.join("SKILL.md").is_file(),
        "the guidance payload is what the with-skill arm needs"
    );
    assert!(
        mirrored.join("scripts/helper.sh").is_file(),
        "legitimate skill tooling stays in the workspace"
    );
    assert!(
        !mirrored.join("evals").exists(),
        "the grader's assertions must not be reachable from the workspace: {}",
        mirrored.join("evals").display()
    );
    assert!(
        skill.join("evals/evals.json").is_file(),
        "the controller's own copy must survive"
    );
}
