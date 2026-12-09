//! `do-harness release notes` — compose and validate the `GitHub` Release body.
//!
//! Port of the retired logic of `scripts/release-notes.sh`: a curated header
//! followed by the merged pull requests since the previous tag, regrouped by
//! the conventional-commit type in each pull request title. Conventional
//! subjects are enforced by the commitlint sensor, so they are the grouping
//! that actually exists. A bullet carrying `!` (a breaking change) is listed
//! under "Breaking changes" instead of its type section, so no entry appears
//! twice; `compose` fails if the regrouped list does not keep every bullet it
//! was given — a silently dropped change is worse than a badly categorized
//! one. Everything is hermetic: the workflow owns the `gh api` network I/O and
//! passes the generated notes in as a file.

use std::borrow::Cow;
use std::fmt::Write;
use std::path::Path;

use anyhow::{Context, Result, bail};

/// The curated-header template the binary carries, so `seed`, `compose` and
/// `self-test` work in an adopting repository that has never had a
/// `.github/release-notes-template.md` of its own (#743).
///
/// It is a symlink into the crate's `assets/`: `cargo package` dereferences it
/// and refuses an `include_str!` that escapes the package root.
pub const EMBEDDED_TEMPLATE: &str = include_str!("../../assets/release-notes-template.md");

/// Self-test fixtures: a fabricated generator output and impact matrix prove
/// the compose/check contract hermetically, without git history or the network.
pub(crate) const SELF_TEST_GENERATED: &str = "\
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

/// The Consumer Impact Matrix fixture: placement and shape, not real history.
pub(crate) const SELF_TEST_IMPACT: &str = "\
## Consumer Impact

| Consumer group | Impact | Action required |
|---|---|---|
| CLI binaries | Breaking | Required — breaking changes to this artifact are detailed above. |
| npm packages | None | None. |
";

/// Artifact-version fixture rows for the self-test.
pub(crate) const SELF_TEST_ARTIFACTS: &str =
    "[{\"name\": \"CLI (binary, release tag)\", \"version\": \"v0.1.3\"}]";

/// Section order for the generated side of the body; "Breaking changes" is
/// first because it is the only section a reader must not miss.
const CATEGORY_ORDER: [&str; 11] = [
    "Breaking changes",
    "Features",
    "Fixes",
    "Performance",
    "Documentation",
    "Refactors",
    "Tests",
    "Reverts",
    "Maintenance",
    "Other changes",
    "New Contributors",
];

/// Sections a reader needs; a missing or empty one fails the check.
const REQUIRED_SECTIONS: [&str; 6] = [
    "Breaking changes",
    "Install",
    "Verify the download",
    "Consumer Impact",
    "Artifacts",
    "Changes",
];

/// The conventional type bucket for a title, when it has one.
fn bucket_for(kind: &str) -> &'static str {
    match kind {
        "feat" => "Features",
        "fix" => "Fixes",
        "perf" => "Performance",
        "docs" => "Documentation",
        "refactor" => "Refactors",
        "test" => "Tests",
        "revert" => "Reverts",
        "chore" | "ci" | "build" | "style" => "Maintenance",
        _ => "Other changes",
    }
}

/// The leading conventional type of a title, when it has one.
fn type_of(title: &str) -> Option<&str> {
    let mut chars = title.char_indices();
    let (_, first) = chars.next()?;
    if !first.is_ascii_lowercase() {
        return None;
    }
    let end = title.find(['(', '!', ':']).unwrap_or(title.len());
    if end == 0 {
        return None;
    }
    let kind = &title[..end];
    if kind.is_empty() || !kind.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    Some(kind)
}

/// The section a change bullet belongs to.
#[must_use]
pub fn bucket_of(title: &str) -> &'static str {
    let Some(kind) = type_of(title) else {
        return "Other changes";
    };
    let colon = title.find(':');
    let breaking = colon.is_some_and(|at| at > 0 && title.as_bytes()[at - 1] == b'!');
    if breaking {
        return "Breaking changes";
    }
    bucket_for(kind)
}

/// Splits a change bullet into its title and its `by @author in URL` trailer.
fn split_trailer(body: &str) -> (&str, &str) {
    let Some(at) = body.rfind(" by @") else {
        return ("", "");
    };
    let trailer = &body[at..];
    let Some(in_at) = trailer.find(" in http") else {
        return ("", "");
    };
    let url = &trailer[in_at + 4..];
    if url.contains(' ') || url.len() <= "s://".len() {
        return ("", "");
    }
    (&body[..at], trailer)
}

/// Regroups a generated changelog, keeping each bullet verbatim and the
/// "Full Changelog" trailer, dropping the generator's own headings and its
/// provenance comment. Returns the body and the bullet counts before and
/// after, so the caller can prove nothing was dropped.
#[must_use]
pub fn regroup(generated: &str) -> (String, usize, usize) {
    let mut buckets: Vec<(&'static str, Vec<String>)> = CATEGORY_ORDER
        .iter()
        .map(|name| (*name, Vec::new()))
        .collect();
    let mut trailer_line = String::new();
    let mut section = "";
    let mut want = 0;
    let mut have = 0;
    for line in generated.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            section = name;
            continue;
        }
        if let Some(body) = line.strip_prefix("* ") {
            want += 1;
            let (title, trailer) = split_trailer(body);
            let title = if trailer.is_empty() { body } else { title };
            let bucket = if section == "New Contributors" {
                "New Contributors"
            } else {
                bucket_of(title)
            };
            if let Some((_, list)) = buckets.iter_mut().find(|(name, _)| *name == bucket) {
                list.push(format!("* {title}{trailer}"));
                have += 1;
            }
            continue;
        }
        if line.starts_with("**Full Changelog**") {
            trailer_line.clone_from(&line.to_owned());
        }
    }
    let mut out = String::new();
    for (name, bullets) in buckets {
        if bullets.is_empty() {
            continue;
        }
        out.push_str("### ");
        out.push_str(name);
        out.push('\n');
        for bullet in bullets {
            out.push_str(&bullet);
            out.push('\n');
        }
    }
    if !trailer_line.is_empty() {
        out.push_str(&trailer_line);
        out.push('\n');
    }
    (out, want, have)
}

/// Substitutes the tag and version placeholders in a curated header.
#[must_use]
pub fn substitute(header: &str, tag: &str) -> String {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    header
        .replace("{{TAG}}", tag)
        .replace("{{VERSION}}", version)
}

/// Composes the release body from files, and writes it to `out`.
///
/// # Errors
///
/// Returns an error when an input file is missing, the regrouping dropped a
/// bullet, or the output cannot be written.
pub fn compose(
    root: &Path,
    tag: &str,
    generated: &Path,
    out: &Path,
    curated: Option<&Path>,
    impact: Option<&Path>,
    artifacts: Option<&Path>,
) -> Result<()> {
    let generated_text = read(generated, "generated notes")?;
    let impact_text = impact.map(|p| read(p, "impact matrix")).transpose()?;
    let artifacts_rows = artifacts
        .map(read_artifacts)
        .transpose()?
        .unwrap_or_default();
    let header = if let Some(path) = curated {
        read(path, "curated header")?
    } else {
        let dated = root.join("docs").join("releases").join(format!("{tag}.md"));
        if dated.is_file() {
            read(&dated, "curated header")?
        } else {
            template(root)?.into_owned()
        }
    };

    let (changes, want, have) = regroup(&generated_text);
    if want != have {
        bail!("regrouping kept {have} of {want} pull requests; every change must reach the body");
    }

    let mut body = String::new();
    body.push_str(&substitute(&header, tag));
    if let Some(impact) = impact_text {
        body.push('\n');
        body.push_str(&impact);
    }
    body.push_str("\n## Artifacts\n\n");
    body.push_str("| Artifact | Version |\n| :--- | :--- |\n");
    for (name, version) in artifacts_rows {
        let _ = writeln!(body, "| {name} | {version} |");
    }
    body.push_str("\n## Changes\n\n");
    body.push_str(&changes);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    std::fs::write(out, body).with_context(|| format!("failed to write {}", out.display()))?;
    Ok(())
}

/// Validates a composed body: every required section present and non-empty.
///
/// # Errors
///
/// Returns an error naming every problem when any check fails.
pub fn check(tag: &str, file: &Path) -> Result<()> {
    let body = read(file, "release notes")?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let mut problems = Vec::new();
    if body.contains("{{TAG}}") || body.contains("{{VERSION}}") {
        problems.push("unsubstituted placeholder remains in the release notes".to_owned());
    }
    let before_changes = body.split("## Changes").next().unwrap_or("");
    if !before_changes.contains(version) {
        problems.push(format!(
            "the curated header does not name the released version ({version})"
        ));
    }
    for section in REQUIRED_SECTIONS {
        let Some(body_of) = section_body(&body, &format!("## {section}")) else {
            problems.push(format!("release notes have no '## {section}' section"));
            continue;
        };
        if body_of.trim().is_empty() {
            problems.push(format!("'## {section}' is empty"));
            continue;
        }
        if section == "Consumer Impact" {
            if !body_of.contains("| Consumer group | Impact | Action required |") {
                problems.push(
                    "'## Consumer Impact' lacks the '| Consumer group | Impact | Action required |' header"
                        .to_owned(),
                );
            }
            if body_of.lines().filter(|l| l.starts_with("| ")).count() < 3 {
                problems.push("'## Consumer Impact' has no data rows".to_owned());
            }
        }
    }
    if !problems.is_empty() {
        bail!(
            "{} problem(s) in the release body: {}",
            problems.len(),
            problems.join("; ")
        );
    }
    println!(
        "release notes OK: {} sections present, version {version} named",
        REQUIRED_SECTIONS.len()
    );
    Ok(())
}

/// The lines after one heading, up to the next heading.
fn section_body<'a>(body: &'a str, heading: &str) -> Option<&'a str> {
    let start = body.find(heading)? + heading.len();
    let rest = &body[start..];
    let end = rest.find("\n## ").map_or(rest.len(), |at| at + 1);
    Some(&rest[..end])
}

/// Writes the curated-header stub for one release, never overwriting: an edit
/// made while the release pull request is open outranks a re-run of the
/// seeding step.
///
/// # Errors
///
/// Returns an error when the tag is not `vMAJOR.MINOR.PATCH` or the stub cannot
/// be written. The repository's own
/// `.github/release-notes-template.md` wins when it exists; otherwise the
/// template embedded in the binary is used, so an adopter's first release does
/// not fail for a file it never had.
pub fn seed(root: &Path, tag: &str, out: Option<&Path>) -> Result<()> {
    if !valid_tag(tag) {
        bail!("seed needs a release tag like v1.2.3, got '{tag}'");
    }
    let out = out.map_or_else(
        || root.join("docs").join("releases").join(format!("{tag}.md")),
        Path::to_path_buf,
    );
    if out.exists() {
        println!(
            "release notes: {} exists; leaving it unchanged",
            out.display()
        );
        return Ok(());
    }
    let bytes = template(root)?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    std::fs::write(&out, bytes.as_bytes())
        .with_context(|| format!("failed to write {}", out.display()))?;
    println!(
        "release notes: seeded {} — edit it before the release pull request merges",
        out.display()
    );
    Ok(())
}

/// The curated-header template for `root`: the repository's own file when it
/// exists, otherwise the copy embedded in the binary.
pub(crate) fn template(root: &Path) -> Result<Cow<'static, str>> {
    let path = root.join(".github").join("release-notes-template.md");
    if !path.is_file() {
        return Ok(Cow::Borrowed(EMBEDDED_TEMPLATE));
    }
    Ok(Cow::Owned(std::fs::read_to_string(&path).with_context(
        || format!("failed to read {}", path.display()),
    )?))
}

/// A plain `vMAJOR.MINOR.PATCH` tag; pre-release and build metadata are refused.
#[must_use]
pub fn valid_tag(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix('v') else {
        return false;
    };
    let parts: Vec<&str> = rest.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn read(path: &Path, what: &str) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("{what} not found: {}", path.display()))
}

/// Reads `--artifacts` JSON: an array of `{ "name": ..., "version": ... }`.
fn read_artifacts(path: &Path) -> Result<Vec<(String, String)>> {
    let text = read(path, "artifact versions")?;
    let value: serde_json::Value =
        serde_json::from_str(&text).context("artifact versions are not valid JSON")?;
    let Some(items) = value.as_array() else {
        bail!("artifact versions must be a JSON array of {{name, version}} objects");
    };
    items
        .iter()
        .map(|item| {
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .context("artifact row lacks a name")?;
            let version = item
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("not declared");
            Ok((name.to_owned(), version.to_owned()))
        })
        .collect()
}

#[cfg(test)]
#[path = "notes_tests.rs"]
mod tests;
