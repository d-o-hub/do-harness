//! Proofs for the skill entry-point link rule (#945).
//!
//! Both directions matter: a resolving entry point passes silently, and every
//! way of writing a destination that does not resolve is reported with the
//! source path, the line, and the target. The first case is the reported defect
//! itself — `.agents/skills/eval-maintenance/SKILL.md` linked
//! `../../docs/cli.md`, which resolves to `.agents/docs/cli.md`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use super::check;

/// Writes one entry point at `.agents/skills/<name>/SKILL.md` with `body`.
fn entry_point(root: &Path, name: &str, body: &str) -> String {
    let rel = format!(".agents/skills/{name}/SKILL.md");
    let path = root.join(&rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, body).unwrap();
    rel
}

/// Writes a file relative to the repository root.
fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn the_reported_drift_link_fails_then_passes() {
    let dir = scratch();
    let root = dir.path();
    write(root, "docs/cli.md", "# CLI\n");
    let source = entry_point(
        root,
        "eval-maintenance",
        "# Eval Maintenance\n\n- See [docs](../../docs/cli.md).\n",
    );

    let findings = check(root, std::slice::from_ref(&source));
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].starts_with(&format!(
        "{source}:3: broken link target '../../docs/cli.md' (file not found: .agents/docs/cli.md)"
    )));

    entry_point(
        root,
        "eval-maintenance",
        "# Eval Maintenance\n\n- See [docs](../../../docs/cli.md).\n",
    );
    assert_eq!(check(root, &[source]), Vec::<String>::new());
}

#[test]
fn a_sibling_reference_resolves() {
    let dir = scratch();
    let root = dir.path();
    write(
        root,
        ".agents/skills/harness/references/heuristics.md",
        "# Lessons\n",
    );
    let source = entry_point(
        root,
        "harness",
        "# Harness\n\nSee [lessons](references/heuristics.md) and\n[the guide](../harness/SKILL.md#harness).\n",
    );
    assert_eq!(check(root, &[source]), Vec::<String>::new());
}

#[test]
fn a_valid_parent_traversal_resolves() {
    let dir = scratch();
    let root = dir.path();
    write(root, ".agents/references/glossary.md", "# Glossary\n");
    let source = entry_point(
        root,
        "harness",
        "# Harness\n\nSee [glossary](../../references/glossary.md).\n",
    );
    assert_eq!(check(root, &[source]), Vec::<String>::new());
}

#[test]
fn a_missing_file_is_reported_with_source_line_and_target() {
    let dir = scratch();
    let root = dir.path();
    let source = entry_point(
        root,
        "harness",
        "# Harness\n\nSee [gone](references/missing.md).\n",
    );
    let findings = check(root, std::slice::from_ref(&source));
    assert_eq!(
        findings,
        vec![format!(
            "{source}:3: broken link target 'references/missing.md' (file not found: .agents/skills/harness/references/missing.md)"
        )]
    );
}

#[test]
fn fenced_and_inline_examples_are_never_links() {
    let dir = scratch();
    let root = dir.path();
    let source = entry_point(
        root,
        "harness",
        "# Harness\n\n```markdown\n[gone](references/missing.md)\n```\n\nUse `[gone](references/missing.md)` as an example.\n",
    );
    assert_eq!(check(root, &[source]), Vec::<String>::new());
}

#[test]
fn a_path_escaping_the_checkout_is_reported_without_touching_it() {
    let dir = scratch();
    let root = dir.path();
    write(root, "docs/cli.md", "# CLI\n");
    let source = entry_point(
        root,
        "harness",
        "# Harness\n\nSee [outside](../../../../docs/cli.md).\n",
    );
    let findings = check(root, std::slice::from_ref(&source));
    assert_eq!(
        findings,
        vec![format!(
            "{source}:3: link target '../../../../docs/cli.md' escapes the repository root"
        )]
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_escaping_the_checkout_is_reported_rather_than_followed() {
    let outside = scratch();
    std::fs::write(outside.path().join("secret.md"), "# Secret\n").unwrap();
    let dir = scratch();
    let root = dir.path();
    let source = entry_point(root, "harness", "# Harness\n\nSee [leak](leak.md).\n");
    let harness = root.join(".agents/skills/harness");
    std::os::unix::fs::symlink(outside.path().join("secret.md"), harness.join("leak.md")).unwrap();
    let findings = check(root, std::slice::from_ref(&source));
    assert_eq!(
        findings,
        vec![format!(
            "{source}:3: link target 'leak.md' escapes the repository root"
        )]
    );
}

#[test]
fn external_and_site_absolute_destinations_are_skipped() {
    let dir = scratch();
    let root = dir.path();
    let source = entry_point(
        root,
        "harness",
        "# Harness\n\nSee [the guide](https://example.invalid/guide.md),\n[mail](mailto:someone@example.invalid), [site](/docs/cli.md), and [here](#harness).\n",
    );
    assert_eq!(check(root, &[source]), Vec::<String>::new());
}

#[test]
fn an_unreadable_entry_point_is_a_finding_not_a_pass() {
    let dir = scratch();
    let root = dir.path();
    let findings = check(root, &[".agents/skills/gone/SKILL.md".to_owned()]);
    assert_eq!(
        findings,
        vec![".agents/skills/gone/SKILL.md:1: cannot read the skill entry point".to_owned()]
    );
}
