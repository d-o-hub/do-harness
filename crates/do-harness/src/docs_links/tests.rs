//! Proofs for the native link gate: slug parity, the parser's boundaries, the
//! policy rules, and both directions of every check.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use super::check;
use super::inventory;
use super::markdown;
use super::slugger::{Slugger, slugify};

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn policy(root: &Path, rules: &str) -> PathBuf {
    let path = root.join("docs/contracts.toml");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("version = 1\n\n{rules}")).unwrap();
    path
}

fn maintained(path: &str) -> String {
    format!("[[rules]]\npath = \"{path}\"\nclassification = \"maintained\"\nreason = \"test\"\n")
}

// ---------- slugger ----------

#[test]
fn slugs_follow_github_slugger() {
    assert_eq!(slugify("Hello, World!"), "hello-world");
    assert_eq!(slugify("`code` and text"), "code-and-text");
    assert_eq!(slugify("Ünïcode Straße"), "ünïcode-straße");
    assert_eq!(slugify("emoji 🚀 rocket"), "emoji--rocket");
    assert_eq!(slugify("  spaced  "), "--spaced--");
}

#[test]
fn repeated_headings_gain_the_reference_suffixes() {
    let mut slugger = Slugger::default();
    assert_eq!(slugger.slug("Repeat"), "repeat");
    assert_eq!(slugger.slug("Repeat"), "repeat-1");
    assert_eq!(slugger.slug("Repeat"), "repeat-2");
    assert_eq!(slugger.slug("Other"), "other");
    assert_eq!(slugger.slug("Repeat"), "repeat-3");
}

// ---------- markdown ----------

#[test]
fn headings_become_anchors_and_code_never_does() {
    let document = markdown::parse(
        "# Top\n\n## Repeat\n\n## Repeat\n\n```rust\n# Not a heading\n[not](a-link.md)\n```\n\n    [also not](b.md)\n",
    );
    assert!(document.anchors.contains("top"));
    assert!(document.anchors.contains("repeat"));
    assert!(document.anchors.contains("repeat-1"));
    assert!(!document.anchors.contains("not-a-heading"));
    assert!(
        document.links.is_empty(),
        "fenced and indented code never yields links: {:?}",
        document.links
    );
}

#[test]
fn links_and_images_carry_their_own_line() {
    let document = markdown::parse("intro\n\nsee [a](./a.md) and ![b](./b.png)\n");
    assert_eq!(document.links.len(), 2);
    assert_eq!(document.links[0].raw_url, "./a.md");
    assert_eq!(document.links[0].line, 3);
    assert!(!document.links[0].is_image);
    assert_eq!(document.links[1].raw_url, "./b.png");
    assert!(document.links[1].is_image);
}

#[test]
fn html_anchors_come_only_from_real_tags() {
    let found = markdown::html_anchors(
        "<a name=\"legacy\"></a><h2 id=\"kept\">x</h2><span data-id=\"rejected\"></span>",
    );
    assert_eq!(found, vec!["legacy".to_owned(), "kept".to_owned()]);
}

#[test]
fn html_anchors_ignore_comments_and_single_quotes_work() {
    let found = markdown::html_anchors("<!-- <a id=\"hidden\"> --><a id='opted'>");
    assert_eq!(found, vec!["opted".to_owned()]);
}

// ---------- inventory ----------

#[test]
fn a_glob_crosses_directories_only_with_a_double_star() {
    let root = scratch();
    let contracts = policy(
        root.path(),
        &format!(
            "{}{}",
            maintained("README.md"),
            "[[rules]]\nglob = \"docs/**\"\nclassification = \"maintained\"\nreason = \"t\"\n\n\
             [[rules]]\npath = \"docs/nested/deep.md\"\nclassification = \"historical\"\nreason = \"t\"\n"
        ),
    );
    write(root.path(), "README.md", "# top\n");
    write(root.path(), "docs/nested/deep.md", "# deep\n");
    let inventory = inventory::discover(root.path(), &contracts, true).unwrap();
    let paths: Vec<&str> = inventory
        .maintained
        .iter()
        .map(|document| document.rel_path.as_str())
        .collect();
    assert_eq!(paths, vec!["README.md"]);
}

#[test]
fn a_more_specific_path_beats_a_broader_glob() {
    let root = scratch();
    let contracts = policy(
        root.path(),
        &format!(
            "{}{}",
            maintained("README.md"),
            "[[rules]]\nglob = \"docs/**\"\nclassification = \"maintained\"\nreason = \"t\"\n\n\
             [[rules]]\npath = \"docs/historical.md\"\nclassification = \"historical\"\nreason = \"t\"\n"
        ),
    );
    write(root.path(), "README.md", "# top\n");
    write(root.path(), "docs/historical.md", "# old\n");
    let inventory = inventory::discover(root.path(), &contracts, true).unwrap();
    assert_eq!(inventory.maintained.len(), 1);
    assert_eq!(inventory.maintained[0].rel_path, "README.md");
}

#[test]
fn an_unclassified_document_fails_closed() {
    let root = scratch();
    let contracts = policy(root.path(), &maintained("README.md"));
    write(root.path(), "README.md", "# top\n");
    write(root.path(), "docs/stray.md", "# stray\n");
    let error = inventory::discover(root.path(), &contracts, true).unwrap_err();
    assert!(error.0.contains("Unclassified"), "{}", error.0);
    assert!(error.0.contains("docs/stray.md"), "{}", error.0);
}

#[test]
fn a_contradicting_tie_is_refused() {
    let root = scratch();
    let contracts = policy(
        root.path(),
        &format!(
            "{}{}{}",
            maintained("README.md"),
            "[[rules]]\nglob = \"docs/a*\"\nclassification = \"maintained\"\nreason = \"t\"\n\n",
            "[[rules]]\nglob = \"docs/a*\"\nclassification = \"vendored\"\nreason = \"t\"\n"
        ),
    );
    write(root.path(), "README.md", "# top\n");
    write(root.path(), "docs/a.md", "# a\n");
    let error = inventory::discover(root.path(), &contracts, true).unwrap_err();
    assert!(error.0.contains("Contradictory"), "{}", error.0);
}

#[test]
fn an_alias_needs_its_target_and_an_empty_policy_is_refused() {
    let root = scratch();
    let contracts = policy(
        root.path(),
        "[[rules]]\npath = \"README.md\"\nclassification = \"canonical_alias\"\nreason = \"t\"\n",
    );
    write(root.path(), "README.md", "# top\n");
    let error = inventory::discover(root.path(), &contracts, true).unwrap_err();
    assert!(error.0.contains("canonical_target"), "{}", error.0);

    let root = scratch();
    let contracts = policy(
        root.path(),
        &maintained("docs/only.md").replace("\"maintained\"", "\"historical\""),
    );
    write(root.path(), "docs/only.md", "# only\n");
    let error = inventory::discover(root.path(), &contracts, true).unwrap_err();
    assert!(error.0.contains("empty"), "{}", error.0);
}

// ---------- check ----------

fn docs_policy(root: &Path, extra: &str) -> PathBuf {
    policy(
        root,
        &format!(
            "[[rules]]\nglob = \"docs/**\"\nclassification = \"maintained\"\nreason = \"t\"\n\n{extra}"
        ),
    )
}

fn checked(root: &Path, contracts: &Path) -> check::Report {
    check::check(root, contracts, true).unwrap()
}

#[test]
fn a_resolving_document_passes_silently() {
    let root = scratch();
    let contracts = docs_policy(root.path(), "");
    write(
        root.path(),
        "docs/a.md",
        "# A\n\n[b](b.md#b-heading) [self](#a)\n",
    );
    write(root.path(), "docs/b.md", "# B heading\n");
    let report = checked(root.path(), &contracts);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(
        report.maintained, 2,
        "both scratch documents are maintained"
    );
}

#[test]
fn a_broken_target_and_a_missing_anchor_are_reported() {
    let root = scratch();
    let contracts = docs_policy(root.path(), "");
    write(
        root.path(),
        "docs/a.md",
        "# A\n\n[x](./missing.md)\n\n[y](b.md#nope)\n",
    );
    write(root.path(), "docs/b.md", "# Real\n");
    let report = checked(root.path(), &contracts);
    assert_eq!(report.errors.len(), 2, "{:?}", report.errors);
    assert!(report.errors[0].contains("broken link target './missing.md'"));
    assert!(
        report.errors[0].contains("docs/a.md:3"),
        "{:?}",
        report.errors
    );
    assert!(report.errors[1].contains("missing anchor '#nope' in docs/b.md"));
}

#[test]
fn a_self_anchor_must_exist_in_the_same_document() {
    let root = scratch();
    let contracts = docs_policy(root.path(), "");
    write(
        root.path(),
        "docs/a.md",
        "# A\n\n[ok](#a) [bad](#nowhere)\n",
    );
    let report = checked(root.path(), &contracts);
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("missing anchor '#nowhere' in docs/a.md"));
}

#[test]
fn an_external_url_is_skipped_and_an_escaping_path_is_refused() {
    let root = scratch();
    let contracts = docs_policy(root.path(), "");
    write(
        root.path(),
        "docs/a.md",
        "# A\n\n[ext](https://example.invalid/x)\n\n[up](../../etc/passwd)\n",
    );
    let report = checked(root.path(), &contracts);
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("escapes the repository root"));
}

#[test]
fn a_canonical_alias_warns_when_its_target_points_outside() {
    let root = scratch();
    // The alias lives in a subdirectory and points at the root README. The
    // README's links resolve from the repository root, so the maintained check
    // is clean — but a distribution that ships `pkg/` alone would cite a file
    // it does not have, which is exactly what the notice reports.
    let contracts = docs_policy(
        root.path(),
        "[[rules]]\npath = \"README.md\"\nclassification = \"maintained\"\nreason = \"t\"\n\n\
         [[rules]]\npath = \"pkg/README.md\"\nclassification = \"canonical_alias\"\n\
         canonical_target = \"README.md\"\nreason = \"t\"\n",
    );
    write(
        root.path(),
        "README.md",
        "# Root\n\n[adopt](docs/getting-started.md)\n",
    );
    write(root.path(), "docs/getting-started.md", "# G\n");
    write(root.path(), "pkg/README.md", "# Package\n");
    let report = checked(root.path(), &contracts);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].contains("distribution-context notice"),
        "{:?}",
        report.warnings
    );
    assert!(
        report.warnings[0].contains("docs/getting-started.md"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn a_missing_policy_is_a_usage_error_not_a_pass() {
    let root = scratch();
    let missing = root.path().join("docs/contracts.toml");
    let error = inventory::discover(root.path(), &missing, true).unwrap_err();
    assert!(error.0.contains("not readable"), "{}", error.0);
}
