//! Both-directions proofs for `release notes`: a check that cannot fail is
//! decoration, so every refusal in the retired script's `--self-test` is
//! ported here against a scratch repository.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use super::*;

const TEMPLATE: &str = "\
# Release {{TAG}}

`{{VERSION}}` is the release this body describes.

## Breaking changes

None this release.

## Install

Install {{TAG}} with the documented channels.

## Verify the download

Verify the {{TAG}} download against `checksums.txt`.
";

const IMPACT: &str = "\
## Consumer Impact

| Consumer group | Impact | Action required |
|---|---|---|
| Adopters | Breaking | Required — see the migration steps above. |
| Packagers | None | None. |
";

const GENERATED: &str = "\
<!-- Release notes generated using configuration in .github/release.yml at main -->

## What's Changed
### Other changes
* feat(cli): add a status command by @contributor in https://github.com/acme/widget/pull/1
* fix(db): close the write lock by @contributor in https://github.com/acme/widget/pull/2
* docs: explain the release gate by @contributor in https://github.com/acme/widget/pull/3
* refactor: split the notes composer by @contributor in https://github.com/acme/widget/pull/4
* chore(deps): bump sha2 by @contributor in https://github.com/acme/widget/pull/5
* feat(api)!: drop the legacy sensor name by @contributor in https://github.com/acme/widget/pull/6
* Merge branch 'main' into topic by @contributor in https://github.com/acme/widget/pull/7

## New Contributors
* @newcomer made their first contribution in https://github.com/acme/widget/pull/8

**Full Changelog**: https://github.com/acme/widget/compare/v0.1.2...v0.1.3
";

const ARTIFACTS: &str = r#"[
  {"name": "CLI (binary, release tag)", "version": "v0.1.3"},
  {"name": "Adoption contract (do-harness.toml)", "version": "1"},
  {"name": "Sensor pack: rust", "version": "0.1.0"}
]"#;

fn scratch() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join(".github")).unwrap();
    std::fs::write(
        root.join(".github").join("release-notes-template.md"),
        TEMPLATE,
    )
    .unwrap();
    std::fs::write(dir.path().join("generated.md"), GENERATED).unwrap();
    std::fs::write(dir.path().join("impact.md"), IMPACT).unwrap();
    std::fs::write(dir.path().join("artifacts.json"), ARTIFACTS).unwrap();
    (dir, root)
}

fn compose_full(root: &Path, dir: &Path, out: &Path) {
    compose(
        root,
        "v0.1.3",
        &dir.join("generated.md"),
        out,
        None,
        Some(&dir.join("impact.md")),
        Some(&dir.join("artifacts.json")),
    )
    .unwrap();
}

fn lines_with(body: &str, needle: &str) -> usize {
    body.lines().filter(|line| line.contains(needle)).count()
}

#[test]
fn a_composed_body_passes_the_check() {
    let (dir, root) = scratch();
    let composed = dir.path().join("composed.md");
    compose_full(&root, dir.path(), &composed);
    let body = std::fs::read_to_string(&composed).unwrap();
    for expected in [
        "### Breaking changes",
        "### Features",
        "### Fixes",
        "### Documentation",
        "### Refactors",
        "### Maintenance",
        "### Other changes",
        "### New Contributors",
    ] {
        assert!(body.lines().any(|l| l == expected), "missing {expected}");
    }
    assert!(body.contains("| CLI (binary, release tag) | v0.1.3 |"));
    assert!(body.contains("| Adoption contract (do-harness.toml) | 1 |"));
    assert!(body.contains("| Sensor pack: rust | 0.1.0 |"));
    let changes_at = body.find("## Changes").unwrap();
    let artifacts_at = body.find("## Artifacts").unwrap();
    let impact_at = body.find("## Consumer Impact").unwrap();
    assert!(
        impact_at < changes_at,
        "the matrix precedes the change list"
    );
    assert!(
        artifacts_at < changes_at,
        "the artifacts table precedes the change list"
    );
    assert!(body.contains("* feat(api)!: drop the legacy sensor name by @contributor"));
    let features = body
        .split("### Features")
        .nth(1)
        .unwrap()
        .split("###")
        .next()
        .unwrap();
    assert!(
        !features.contains("api)!"),
        "a breaking change is not also under its type section"
    );
    let contributors = body
        .split("### New Contributors")
        .nth(1)
        .unwrap()
        .split("###")
        .next()
        .unwrap();
    assert!(contributors.contains("made their first contribution"));
    let other = body
        .split("### Other changes")
        .nth(1)
        .unwrap()
        .split("###")
        .next()
        .unwrap();
    assert!(
        !other.contains("made their first contribution"),
        "a contributor line is not a change"
    );
    assert_eq!(lines_with(GENERATED, "* "), lines_with(&body, "* "));
    assert_eq!(count_bullets(GENERATED), count_bullets(&body));
    check("v0.1.3", &composed).unwrap();
}

fn count_bullets(text: &str) -> usize {
    text.lines().filter(|l| l.starts_with("* ")).count()
}

#[test]
fn a_bare_generated_dump_is_rejected_and_the_reasons_are_named() {
    let (dir, _root) = scratch();
    let dump = dir.path().join("dump.md");
    std::fs::write(&dump, GENERATED).unwrap();
    let err = check("v0.1.3", &dump).unwrap_err();
    let text = format!("{err:#}");
    assert!(
        text.contains("## Install"),
        "the rejection names the missing sections: {text}"
    );
}

#[test]
fn an_unsubstituted_placeholder_is_rejected() {
    let (dir, root) = scratch();
    let composed = dir.path().join("composed.md");
    compose_full(&root, dir.path(), &composed);
    let body = std::fs::read_to_string(&composed).unwrap();
    let placeholder = dir.path().join("placeholder.md");
    std::fs::write(&placeholder, body.replace("v0.1.3", "{{TAG}}")).unwrap();
    assert!(check("v0.1.3", &placeholder).is_err());
}

#[test]
fn an_emptied_required_section_is_rejected_by_name() {
    let (dir, root) = scratch();
    let composed = dir.path().join("composed.md");
    compose_full(&root, dir.path(), &composed);
    let body = std::fs::read_to_string(&composed).unwrap();
    let emptied = body.replacen(
        "## Breaking changes\n\nNone this release.\n",
        "## Breaking changes\n",
        1,
    );
    let file = dir.path().join("empty-section.md");
    std::fs::write(&file, emptied).unwrap();
    let err = check("v0.1.3", &file).unwrap_err();
    assert!(format!("{err:#}").contains("'## Breaking changes' is empty"));
}

#[test]
fn a_body_without_the_impact_matrix_is_rejected() {
    let (dir, root) = scratch();
    let out = dir.path().join("no-impact.md");
    compose(
        &root,
        "v0.1.3",
        &dir.path().join("generated.md"),
        &out,
        None,
        None,
        None,
    )
    .unwrap();
    let err = check("v0.1.3", &out).unwrap_err();
    assert!(format!("{err:#}").contains("## Consumer Impact"));
}

#[test]
fn a_header_only_impact_matrix_is_rejected() {
    let (dir, root) = scratch();
    let empty_impact = dir.path().join("empty-impact.md");
    std::fs::write(
        &empty_impact,
        "## Consumer Impact\n\n| Consumer group | Impact | Action required |\n|---|---|---|\n",
    )
    .unwrap();
    let out = dir.path().join("empty-matrix.md");
    compose(
        &root,
        "v0.1.3",
        &dir.path().join("generated.md"),
        &out,
        None,
        Some(&empty_impact),
        None,
    )
    .unwrap();
    let err = check("v0.1.3", &out).unwrap_err();
    assert!(format!("{err:#}").contains("has no data rows"));
}

#[test]
fn a_body_without_the_artifacts_section_is_rejected() {
    let (dir, root) = scratch();
    let composed = dir.path().join("composed.md");
    compose_full(&root, dir.path(), &composed);
    let body = std::fs::read_to_string(&composed).unwrap();
    let start = body.find("## Artifacts").unwrap();
    let end = body.find("## Changes").unwrap();
    let without = format!("{}{}", &body[..start], &body[end..]);
    let file = dir.path().join("no-artifacts.md");
    std::fs::write(&file, without).unwrap();
    let err = check("v0.1.3", &file).unwrap_err();
    assert!(format!("{err:#}").contains("## Artifacts"));
}

/// An adopting repository has no `.github/release-notes-template.md` and no
/// `docs/releases/`: `compose` and `seed` must fall back to the template the
/// binary carries instead of failing closed on a file the adopter never had.
#[test]
fn an_adopter_without_a_template_uses_the_embedded_copy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("adopter");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(dir.path().join("generated.md"), GENERATED).unwrap();
    std::fs::write(dir.path().join("impact.md"), IMPACT).unwrap();
    std::fs::write(dir.path().join("artifacts.json"), ARTIFACTS).unwrap();

    // Composition falls back to the embedded copy and still passes the check.
    let composed = dir.path().join("composed.md");
    compose_full(&root, dir.path(), &composed);
    let body = std::fs::read_to_string(&composed).unwrap();
    assert!(body.starts_with(&substitute(EMBEDDED_TEMPLATE, "v0.1.3")));
    check("v0.1.3", &composed).expect("the embedded template satisfies the check");

    // A curated file for the tag still outranks it.
    let dated = root.join("docs").join("releases").join("v0.1.3.md");
    std::fs::create_dir_all(dated.parent().unwrap()).unwrap();
    std::fs::write(&dated, "# Release {{TAG}}\n\nCustom header.\n").unwrap();
    compose_full(&root, dir.path(), &composed);
    assert!(
        std::fs::read_to_string(&composed)
            .unwrap()
            .starts_with("# Release v0.1.3")
    );

    // Seeding never overwrites that file, and a fresh tag seeds the embedded
    // copy byte for byte.
    seed(&root, "v0.1.3", None).unwrap();
    assert_eq!(
        std::fs::read_to_string(&dated).unwrap(),
        "# Release {{TAG}}\n\nCustom header.\n"
    );
    seed(&root, "v0.2.0", None).unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join("docs").join("releases").join("v0.2.0.md")).unwrap(),
        EMBEDDED_TEMPLATE
    );
}

#[test]
fn seed_is_byte_identical_never_overwrites_and_refuses_bad_tags() {
    let (dir, root) = scratch();
    let stub = dir.path().join("stub.md");
    seed(&root, "v0.1.3", Some(&stub)).unwrap();
    let template = std::fs::read(root.join(".github").join("release-notes-template.md")).unwrap();
    assert_eq!(
        std::fs::read(&stub).unwrap(),
        template,
        "the stub is byte-identical"
    );
    std::fs::write(
        &stub,
        std::fs::read_to_string(&stub).unwrap() + "edited during review\n",
    )
    .unwrap();
    seed(&root, "v0.1.3", Some(&stub)).unwrap();
    assert!(
        std::fs::read_to_string(&stub)
            .unwrap()
            .ends_with("edited during review\n"),
        "a second seed never overwrites an edit"
    );
    let rejected = dir.path().join("no-v-prefix.md");
    assert!(seed(&root, "0.1.3", Some(&rejected)).is_err());
    assert!(!rejected.exists(), "a rejected tag writes nothing");
}

#[test]
fn an_unedited_seeded_stub_passes_the_check() {
    let (dir, root) = scratch();
    let stub = dir.path().join("stub.md");
    seed(&root, "v0.1.3", Some(&stub)).unwrap();
    let out = dir.path().join("stubbed.md");
    compose(
        &root,
        "v0.1.3",
        &dir.path().join("generated.md"),
        &out,
        Some(&stub),
        Some(&dir.path().join("impact.md")),
        Some(&dir.path().join("artifacts.json")),
    )
    .unwrap();
    check("v0.1.3", &out).unwrap();
}

#[test]
fn the_regrouping_drops_no_bullet_and_files_every_type() {
    let (body, want, have) = regroup(GENERATED);
    assert_eq!(want, have);
    assert!(body.contains("**Full Changelog**"));
    for expected in [
        "### Features",
        "### Fixes",
        "### Documentation",
        "### Refactors",
        "### Maintenance",
        "### Breaking changes",
        "### Other changes",
        "### New Contributors",
    ] {
        assert!(body.lines().any(|l| l == expected), "missing {expected}");
    }
    assert!(
        !body.contains("## What's Changed"),
        "the generator's own headings are dropped"
    );
    assert!(
        !body.contains("Release notes generated using"),
        "the provenance comment is dropped"
    );
}

#[test]
fn tag_validation_refuses_pre_release_and_build_metadata() {
    assert!(valid_tag("v1.2.3"));
    assert!(!valid_tag("1.2.3"));
    assert!(!valid_tag("v1.2.3-rc.1"));
    assert!(!valid_tag("v1.2.3+build"));
    assert!(!valid_tag("v1.2"));
}

#[test]
fn the_substitution_covers_tag_and_version() {
    assert_eq!(substitute("{{TAG}} {{VERSION}}", "v0.1.3"), "v0.1.3 0.1.3");
}
