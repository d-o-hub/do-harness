//! Unit table for `skills docs` (#799), replacing the ported script's checks.
//!
//! Both directions matter: a guide that matches the tree must pass, and each
//! rule must fail when the guide breaks it. A drift gate that cannot fail is
//! decoration.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use super::{DocsError, check, run};
use crate::report::Format;

/// Writes one catalogued skill under `.agents/skills/<name>/SKILL.md`.
fn skill(root: &Path, name: &str) {
    let dir = root.join(".agents/skills").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: the {name} skill\n---\n\n# {name}\n"),
    )
    .unwrap();
}

/// Writes `docs/skills.md` with the given catalog rows.
fn guide(root: &Path, rows: &[(&str, &str)]) {
    let mut body = String::from("# Skills\n\nSee `docs/cli.md` for the command reference.\n\n");
    body.push_str("| Skill | Purpose |\n|-------|---------|\n");
    for (name, purpose) in rows {
        let row = format!("| `{name}` | {purpose} |\n");
        body.push_str(&row);
    }
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("docs/cli.md"), "# CLI\n").unwrap();
    std::fs::write(root.join("docs/skills.md"), body).unwrap();
}

/// Writes a README whose `## Skills` section cites `extra`.
fn readme(root: &Path, extra: &str) {
    std::fs::write(
        root.join("README.md"),
        format!(
            "# Project\n\n## Skills\n\nSee [the catalog](docs/skills.md) and `.agents/skills/`.{extra}\n\n## CI\n\nUnrelated.\n"
        ),
    )
    .unwrap();
}

/// A workspace whose guide and tree agree on one skill.
fn matching(dir: &Path) {
    skill(dir, "harness");
    guide(
        dir,
        &[("harness", "Feedforward guides plus feedback sensors")],
    );
    readme(dir, "");
}

/// The message of every finding, for assertions.
fn messages(report: &super::Report) -> Vec<&str> {
    report
        .findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect()
}

#[test]
fn a_matching_catalogue_passes() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    let report = check(dir.path(), false).expect("a matching catalogue is not a usage error");
    assert_eq!(report.skills, 1);
    assert_eq!(report.entry_points, 1);
    assert_eq!(messages(&report), Vec::<&str>::new());
}

/// Writes one skill whose entry point ends with `tail`.
fn skill_with_tail(root: &Path, name: &str, tail: &str) {
    let dir = root.join(".agents/skills").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: the {name} skill\n---\n\n# {name}\n\n{tail}\n"),
    )
    .unwrap();
}

#[test]
fn a_broken_entry_point_link_is_a_finding_naming_source_line_and_target() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    skill_with_tail(dir.path(), "harness", "See [the CLI](../../docs/cli.md).");
    let report = check(dir.path(), false).unwrap();
    let source = ".agents/skills/harness/SKILL.md";
    assert!(
        messages(&report).contains(
            &format!("{source}:8: broken link target '../../docs/cli.md' (file not found: .agents/docs/cli.md)")
                .as_str()
        ),
        "{:?}",
        messages(&report)
    );
}

#[test]
fn a_resolving_entry_point_link_is_not_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    skill_with_tail(
        dir.path(),
        "harness",
        "See [the CLI](../../../docs/cli.md).",
    );
    let report = check(dir.path(), false).unwrap();
    assert_eq!(messages(&report), Vec::<&str>::new());
}

#[test]
fn a_skill_missing_from_the_guide_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    skill(dir.path(), "spike-runner");
    let report = check(dir.path(), false).unwrap();
    assert_eq!(report.skills, 2);
    assert!(
        messages(&report).iter().any(
            |message| message.contains("is missing skill 'spike-runner'")
                && message.contains("--fix")
        ),
        "{:?}",
        messages(&report)
    );
}

#[test]
fn a_documented_skill_that_is_gone_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    guide(
        dir.path(),
        &[
            ("harness", "Feedforward guides plus feedback sensors"),
            ("retired", "A skill nobody kept"),
        ],
    );
    let report = check(dir.path(), false).unwrap();
    let stale = messages(&report)
        .into_iter()
        .find(|message| message.contains("names stale skill 'retired'"))
        .expect("a stale row is a finding");
    assert!(
        stale.contains("docs/skills.md:8"),
        "the finding names the row: {stale}"
    );
}

#[test]
fn a_hyphenated_path_is_scanned_whole() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    std::fs::write(dir.path().join("scripts-hyphenated.sh"), "").ok();
    std::fs::create_dir_all(dir.path().join("scripts")).unwrap();
    std::fs::write(dir.path().join("scripts/check-skills-sync.sh"), "").unwrap();
    readme(
        dir.path(),
        " See `.agents/skills/` and `scripts/check-skills-sync.sh`.",
    );
    let report = check(dir.path(), false).unwrap();
    assert_eq!(messages(&report), Vec::<&str>::new());
}

#[test]
fn a_documented_path_that_does_not_exist_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    readme(dir.path(), " See `scripts/gone.sh` for details.");
    let report = check(dir.path(), false).unwrap();
    assert!(
        messages(&report)
            .iter()
            .any(|message| message.contains("documented path 'scripts/gone.sh' does not exist")),
        "{:?}",
        messages(&report)
    );
}

#[test]
fn a_skill_named_like_a_path_prefix_is_not_a_path_claim() {
    let dir = tempfile::tempdir().unwrap();
    skill(dir.path(), "harness");
    skill(dir.path(), "crates-io-name-check");
    guide(
        dir.path(),
        &[
            ("harness", "Feedforward guides"),
            ("crates-io-name-check", "Verify crates.io name availability"),
        ],
    );
    readme(dir.path(), "");
    let report = check(dir.path(), false).unwrap();
    assert_eq!(messages(&report), Vec::<&str>::new());
}

#[test]
fn a_readme_without_the_pointer_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    skill(dir.path(), "harness");
    guide(dir.path(), &[("harness", "Feedforward guides")]);
    std::fs::write(
        dir.path().join("README.md"),
        "# Project\n\n## Skills\n\nSkills live in `.agents/skills/`.\n\n## CI\n",
    )
    .unwrap();
    let report = check(dir.path(), false).unwrap();
    assert!(
        messages(&report)
            .iter()
            .any(|message| message.contains("does not point at docs/skills.md")),
        "{:?}",
        messages(&report)
    );
}

#[test]
fn a_numbered_heuristic_citation_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    std::fs::create_dir_all(dir.path().join("plans")).unwrap();
    std::fs::write(
        dir.path().join("plans/example-epic.md"),
        "# Epic\n\nAs harness heuristic 18 says, measure first.\n",
    )
    .unwrap();
    let report = check(dir.path(), false).unwrap();
    let numbered = messages(&report)
        .into_iter()
        .find(|message| message.contains("cites a numbered heuristic"))
        .expect("a numbered citation is a finding");
    assert!(numbered.contains("plans/example-epic.md:3"), "{numbered}");
}

#[test]
fn a_missing_heuristics_file_citation_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    std::fs::create_dir_all(dir.path().join("plans")).unwrap();
    std::fs::write(
        dir.path().join("plans/example-epic.md"),
        "# Epic\n\nSee `.agents/skills/harness/references/heuristics.md`.\n",
    )
    .unwrap();
    let report = check(dir.path(), false).unwrap();
    assert!(
        messages(&report).iter().any(|message| message
            .contains("cites harness/references/heuristics.md, which does not exist")),
        "{:?}",
        messages(&report)
    );

    std::fs::create_dir_all(dir.path().join(".agents/skills/harness/references")).unwrap();
    std::fs::write(
        dir.path()
            .join(".agents/skills/harness/references/heuristics.md"),
        "# Heuristics\n",
    )
    .unwrap();
    let report = check(dir.path(), false).unwrap();
    assert_eq!(messages(&report), Vec::<&str>::new());
}

#[test]
fn an_empty_skill_tree_is_a_usage_style_violation() {
    let dir = tempfile::tempdir().unwrap();
    guide(dir.path(), &[]);
    readme(dir.path(), "");
    let error = check(dir.path(), false).unwrap_err();
    assert!(matches!(error, DocsError::Violation(_)), "{error:?}");
    assert!(error.to_string().contains("empty catalog"), "{error}");
}

#[test]
fn a_missing_guide_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    skill(dir.path(), "harness");
    readme(dir.path(), "");
    let error = check(dir.path(), false).unwrap_err();
    assert!(matches!(error, DocsError::Usage(_)), "{error:?}");
}

#[test]
fn fix_rebuilds_the_table_and_keeps_purposes() {
    let dir = tempfile::tempdir().unwrap();
    skill(dir.path(), "harness");
    skill(dir.path(), "spike-runner");
    guide(
        dir.path(),
        &[
            ("harness", "Feedforward guides plus feedback sensors"),
            ("retired", "A skill nobody kept"),
        ],
    );
    readme(dir.path(), "");
    run(dir.path(), true, false, Format::Text).expect("--fix succeeds");

    let body = std::fs::read_to_string(dir.path().join("docs/skills.md")).unwrap();
    assert!(
        body.contains("| `harness` | Feedforward guides plus feedback sensors |"),
        "{body}"
    );
    assert!(body.contains("| `spike-runner` |  |"), "{body}");
    assert!(!body.contains("retired"), "{body}");
    assert!(
        body.contains("See `docs/cli.md` for the command reference."),
        "prose outside the table is preserved: {body}"
    );

    let report = check(dir.path(), false).unwrap();
    let remaining = messages(&report);
    assert!(
        remaining.iter().all(|message| !message.contains("--fix")),
        "one --fix converges to green: {remaining:?}"
    );
}

#[test]
fn fix_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    let before = std::fs::read_to_string(dir.path().join("docs/skills.md")).unwrap();
    run(dir.path(), true, false, Format::Text).expect("--fix succeeds on a matching guide");
    let after = std::fs::read_to_string(dir.path().join("docs/skills.md")).unwrap();
    assert_eq!(before, after);
}

#[test]
fn run_reports_findings_as_exit_one() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    readme(dir.path(), " See `docs/gone.md` for details.");
    let error = run(dir.path(), false, false, Format::Text).unwrap_err();
    assert!(matches!(error, DocsError::Violation(_)), "{error:?}");
}

#[test]
fn run_accepts_a_matching_guide_in_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    matching(dir.path());
    run(dir.path(), false, false, Format::Text).expect("a matching guide passes");
    run(dir.path(), false, false, Format::Json).expect("a matching guide passes as JSON");
    run(dir.path(), true, false, Format::Json).expect("--fix renders JSON");
}
