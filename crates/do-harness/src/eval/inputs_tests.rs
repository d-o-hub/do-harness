//! Tests for the fixture input allowlist (#805).
//!
//! The grader owns `evals/`; what the evaluated subject may read outside its
//! own skill directory is a fixture declaration. These tests pin both halves:
//! a declaring fixture gets exactly its declared set, and no declaration can
//! reach the grader's private tree.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use super::fixture::input_policy;
use super::grading::SkillEvals;
use crate::eval_sandbox::{InputPolicy, Sandbox};

fn parsed(json: &str) -> SkillEvals {
    serde_json::from_str(json).unwrap()
}

fn fixture(version: u32, inputs: &[&str]) -> String {
    let declared: Vec<String> = inputs.iter().map(|entry| format!("\"{entry}\"")).collect();
    format!(
        r#"{{
          "skill_name": "demo",
          "fixture_version": {version},
          "agent_inputs": [{}],
          "evals": [
            {{
              "id": 1,
              "prompt": "run the task",
              "expected_output": "the task ran",
              "files": [],
              "assertions": ["exists:."]
            }}
          ]
        }}"#,
        declared.join(", ")
    )
}

/// A repository whose skill text names two repository files: a task brief the
/// subject needs and a solution it must not be handed.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let skill = dir.path().join(".agents/skills/demo");
    fs::create_dir_all(skill.join("evals")).unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    fs::write(dir.path().join("docs/task.md"), "task brief\n").unwrap();
    fs::write(dir.path().join("docs/solution.md"), "the answer\n").unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: demo\n---\nRead docs/task.md, never docs/solution.md.\n",
    )
    .unwrap();
    fs::write(
        skill.join("evals/evals.json"),
        "{\"skill_name\":\"demo\",\"evals\":[]}",
    )
    .unwrap();
    dir
}

/// An absent key is the legacy contract, so existing fixtures keep parsing
/// without an edit (the compatibility half of the migration).
#[test]
fn an_absent_fixture_version_reads_as_the_legacy_contract() {
    let evals = parsed(r#"{"skill_name": "demo", "evals": []}"#);
    assert_eq!(evals.fixture_version, 1);
    assert_eq!(evals.agent_inputs, Vec::<String>::new());
}

/// A declaring fixture hands the subject its declared inputs and nothing else,
/// even when its own text names more repository paths than it declares.
#[test]
fn a_declaring_fixture_mirrors_only_what_it_declares() {
    let dir = repo();
    let skill = dir.path().join(".agents/skills/demo");
    let evals = parsed(&fixture(2, &["docs/task.md"]));

    let policy = input_policy(dir.path(), &evals).unwrap();
    assert_eq!(
        policy,
        InputPolicy::Declared(vec!["docs/task.md".to_owned()]),
        "the declaration is the allowlist"
    );
    assert_eq!(policy.source(), "declared");
    assert_eq!(policy.declared(), 1);

    let sandbox = Sandbox::for_skill(dir.path(), &skill, "demo", &policy).unwrap();
    let root = sandbox.root();
    assert!(
        root.join("docs/task.md").is_file(),
        "the declared task input must be readable"
    );
    assert!(
        !root.join("docs/solution.md").exists(),
        "an undeclared repository path must not be readable"
    );
    assert!(
        !root.join(".agents/skills/demo/evals").exists(),
        "the grader tree is never mirrored"
    );
}

/// The control: a legacy fixture keeps the pre-#805 derivation, so a fixture
/// that has not migrated still measures the same task it measured before.
#[test]
fn a_legacy_fixture_keeps_deriving_its_inputs() {
    let dir = repo();
    let skill = dir.path().join(".agents/skills/demo");
    let evals = parsed(&fixture(1, &[]));

    let policy = input_policy(dir.path(), &evals).unwrap();
    assert_eq!(policy, InputPolicy::Derived);
    assert_eq!(policy.source(), "derived");

    let sandbox = Sandbox::for_skill(dir.path(), &skill, "demo", &policy).unwrap();
    let root = sandbox.root();
    assert!(root.join("docs/task.md").is_file());
    assert!(
        root.join("docs/solution.md").is_file(),
        "a legacy fixture still mirrors the paths its text names"
    );
}

/// A declaration naming the grader's own fixture is refused: reading the
/// assertions would answer the task instead of measuring it.
#[test]
fn a_declared_grader_path_is_refused() {
    let dir = repo();
    let declared = ".agents/skills/demo/evals/evals.json";
    let err = input_policy(dir.path(), &parsed(&fixture(2, &[declared]))).unwrap_err();
    let message = format!("{err:#}");
    assert!(message.contains("grader-private"), "{message}");
    assert!(message.contains(declared), "{message}");
}

/// Another skill's grader is just as private as the evaluated skill's.
#[test]
fn another_skills_grader_path_is_refused() {
    let dir = repo();
    let other = dir.path().join(".agents/skills/other/evals");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("evals.json"), "{\"evals\": []}").unwrap();

    let declared = ".agents/skills/other/evals/evals.json";
    let err = input_policy(dir.path(), &parsed(&fixture(2, &[declared]))).unwrap_err();
    assert!(format!("{err:#}").contains("grader-private"));
}

/// A symlink whose target is the grader tree is refused on the resolved path,
/// not on the spelling of the entry.
#[cfg(unix)]
#[test]
fn a_symlink_into_the_grader_tree_is_refused() {
    let dir = repo();
    let target = dir.path().join(".agents/skills/demo/evals/evals.json");
    std::os::unix::fs::symlink(&target, dir.path().join("docs/link.json")).unwrap();

    let err = input_policy(dir.path(), &parsed(&fixture(2, &["docs/link.json"]))).unwrap_err();
    assert!(format!("{err:#}").contains("grader-private"));
}

/// A declaration must stay inside the repository: no parent hop, no root, no
/// drive prefix.
#[test]
fn a_declaration_outside_the_repository_is_refused() {
    let dir = repo();
    for entry in ["../outside.md", "/etc/hostname", "docs/../../escape.md"] {
        let err = input_policy(dir.path(), &parsed(&fixture(2, &[entry])))
            .expect_err("a path outside the repository is not a task input");
        let message = format!("{err:#}");
        assert!(message.contains(entry), "{entry}: {message}");
        assert!(
            message.contains("inside the repository"),
            "{entry}: {message}"
        );
    }
}

/// A declared path that does not exist is refused instead of silently
/// mirroring nothing, which would grade a task different from the declared one.
#[test]
fn a_declaration_of_a_missing_path_is_refused() {
    let dir = repo();
    let err = input_policy(dir.path(), &parsed(&fixture(2, &["docs/absent.md"]))).unwrap_err();
    assert!(format!("{err:#}").contains("not readable"));
}

/// A declaration reaches the sandbox once per entry, however it is spelled.
#[test]
fn duplicate_declarations_mirror_once() {
    let dir = repo();
    let evals = parsed(&fixture(
        2,
        &["docs/task.md", "docs/task.md", "docs/task.md/"],
    ));
    let policy = input_policy(dir.path(), &evals).unwrap();
    assert_eq!(
        policy,
        InputPolicy::Declared(vec!["docs/task.md".to_owned()]),
        "identical entries collapse, and a trailing separator is the same path"
    );
}

/// A fixture written for a newer contract is refused rather than read with the
/// fields this binary happens to understand.
#[test]
fn a_fixture_from_a_newer_contract_is_refused() {
    let dir = repo();
    let err = input_policy(dir.path(), &parsed(&fixture(3, &[]))).unwrap_err();
    let message = format!("{err:#}");
    assert!(message.contains("newer than"), "{message}");
    assert!(message.contains("upgrade do-harness"), "{message}");
}

/// A legacy fixture cannot declare inputs: the contract it declares is the
/// version without an allowlist, so the fix is the migration, not a silent
/// reading of a field that version does not define.
#[test]
fn a_legacy_fixture_cannot_declare_inputs() {
    let dir = repo();
    let err = input_policy(dir.path(), &parsed(&fixture(1, &["docs/task.md"]))).unwrap_err();
    let message = format!("{err:#}");
    assert!(message.contains("fixture_version"), "{message}");
    assert!(message.contains("\"fixture_version\": 2"), "{message}");
}
