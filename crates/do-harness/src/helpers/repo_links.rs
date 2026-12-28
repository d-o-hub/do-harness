//! `do-harness helpers repo-links`: no shipped surface may name this
//! repository where the *current* one is meant, natively.
//!
//! Port of `scripts/check-repo-links.sh` (#684). A tool that names its own
//! repository where an adopting checkout's repository belongs is wrong
//! everywhere it ships, and the failure is silent because the string is a
//! plausible link rather than a crash: `feedback` files an adopter's incident
//! against this project, and a readiness or metrics report attributes another
//! repository's checks.
//!
//! Scope, unchanged from the script: `crates/**/src/**/*.rs` outside test
//! modules, the scaffolded `crates/do-harness/templates/**`, and the
//! `scripts/*.sh` release scripts. This project's own documentation, test
//! fixtures and test code describe or exercise the tool rather than ship as its
//! behaviour, so they stay out of scope.
//!
//! `--self-test` proves both directions hermetically: a leak is rejected, test
//! code and identity surfaces are not, and a deriving surface passes without
//! being exempted.

use std::path::{Path, PathBuf};

use crate::helpers::HelperError;

/// The literal that gives away an assumed repository.
///
/// Crate-visible because the release scaffold's self-test proves the artifacts
/// it renders carry it only on the install line.
pub(crate) const MARKER: &str = "d-o-hub";

/// Surfaces where the literal is the tool's own identity rather than an
/// assumption about the caller's repository. Keep this list small; a new entry
/// needs its reason here.
const ALLOWED: [&str; 11] = [
    // The crate's own docs.rs landing link.
    "crates/do-harness/src/lib.rs",
    // The install line an adopting repository needs to install the tool at all.
    "crates/do-harness/templates/AGENTS.md",
    // Pointer to the assertion grammar that ships with the tool.
    "crates/do-harness/templates/skills/skill-creator/SKILL.md",
    // `DO_HARNESS_REPO` overridable default for release downloads.
    "scripts/install.sh",
    // `${GITHUB_REPOSITORY:-…}` fallback inside a remediation message.
    "scripts/publish-npm.sh",
    // Provenance note in a module doc comment: names where the waiver classes
    // were measured. The string is never emitted and never stands in for a
    // repository.
    "crates/do-harness/src/pr/waivers.rs",
    // The tool's own issue tracker is its identity surface: a CLI defect is
    // filed here, and `DO_HARNESS_REPO` overrides the default.
    "crates/do-harness/src/feedback/report.rs",
    // Self-test fixture changelogs: synthetic pull-request bullets for the
    // composer, not an assumption about the caller's repository.
    "scripts/release-notes.sh",
    // This check, whose own list and self-test fixtures name the literal it
    // hunts.
    "crates/do-harness/src/helpers/repo_links.rs",
    // The install line the generated proposal workflow runs to bootstrap the
    // tool in an adopting repository, which is exactly the exception this
    // contract documents: a link back here only for the binary. The generated
    // release workflow's chain jobs (the journal-recording preflight and the
    // receipt) install the same binary for the same reason.
    "crates/do-harness/src/release/scaffold/render/workflows.rs",
    "crates/do-harness/src/release/scaffold/render/chain.rs",
];

/// Whether `relative` is an allowlisted identity surface.
fn is_allowed(relative: &str) -> bool {
    ALLOWED.contains(&relative)
}

/// Whether a `crates/**` path is test code rather than shipped behaviour.
///
/// Test code is a fixture: it names this repository to exercise the tool, so a
/// `tests` module beneath `src` and a `*_tests.rs` sibling are out of scope.
fn is_test_code(relative: &str) -> bool {
    if relative.ends_with("_tests.rs") {
        return true;
    }
    let Some(src) = relative.split('/').position(|segment| segment == "src") else {
        return false;
    };
    relative
        .split('/')
        .skip(src + 1)
        .any(|segment| segment == "tests")
}

/// Whether `relative` is in the scanned `crates/**/src/**/*.rs` scope.
fn is_shipped_source(relative: &str) -> bool {
    // `-name '*.rs'` matches `.RS` on Windows and macOS but not on Linux, so the
    // extension compares case-insensitively to keep one verdict on every host;
    // the directory segments stay case-sensitive, as `find -path` is.
    let rust_source = Path::new(relative)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rs"));
    relative.starts_with("crates/")
        && rust_source
        && relative.contains("/src/")
        && !is_test_code(relative)
}

/// Every file under `directory`, recursively.
fn walk(directory: &Path, found: &mut Vec<PathBuf>) -> Result<(), HelperError> {
    let entries = std::fs::read_dir(directory).map_err(|error| {
        HelperError::Usage(format!(
            "error: cannot read {}: {error}",
            directory.display()
        ))
    })?;
    for entry in entries {
        let path = entry
            .map_err(|error| {
                HelperError::Usage(format!(
                    "error: cannot read {}: {error}",
                    directory.display()
                ))
            })?
            .path();
        if path.is_dir() {
            walk(&path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

/// The shipped surfaces to scan, deterministically ordered.
fn surfaces(root: &Path) -> Result<Vec<PathBuf>, HelperError> {
    let mut found = Vec::new();
    let crates = root.join("crates");
    if crates.is_dir() {
        let mut all = Vec::new();
        walk(&crates, &mut all)?;
        found.extend(all.into_iter().filter(|path| {
            path.strip_prefix(root)
                .ok()
                .and_then(|relative| relative.to_str())
                .is_some_and(|relative| is_shipped_source(&relative.replace('\\', "/")))
        }));
    }
    let templates = root.join("crates").join("do-harness").join("templates");
    if templates.is_dir() {
        walk(&templates, &mut found)?;
    }
    let scripts = root.join("scripts");
    if scripts.is_dir() {
        let entries = std::fs::read_dir(&scripts).map_err(|error| {
            HelperError::Usage(format!("error: cannot read {}: {error}", scripts.display()))
        })?;
        for entry in entries {
            let path = entry
                .map_err(|error| {
                    HelperError::Usage(format!("error: cannot read {}: {error}", scripts.display()))
                })?
                .path();
            if path.is_file() && path.extension().and_then(std::ffi::OsStr::to_str) == Some("sh") {
                found.push(path);
            }
        }
    }
    found.sort();
    found.dedup();
    Ok(found)
}

/// The lines of `content` mentioning [`MARKER`], as `  <n>:<line>`.
fn mentioned_lines(content: &str) -> Vec<String> {
    content
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(MARKER))
        .map(|(index, line)| format!("  {}:{line}", index + 1))
        .collect()
}

/// Scans the shipped surfaces under `root`, reporting each leak on stderr.
fn scan(root: &Path) -> Result<(), HelperError> {
    let mut failures = 0usize;
    for path in surfaces(root)? {
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if is_allowed(&relative) {
            continue;
        }
        let content = std::fs::read(&path)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default();
        let mentions = mentioned_lines(&content);
        if mentions.is_empty() {
            continue;
        }
        eprintln!(
            "check-repo-links: {relative} names {MARKER}; derive the current repository instead"
        );
        for mention in mentions {
            eprintln!("{mention}");
        }
        failures += 1;
    }
    if failures == 0 {
        println!("check-repo-links OK: no shipped surface assumes this repository");
        return Ok(());
    }
    Err(HelperError::Violation(format!(
        "check-repo-links FAIL: {failures} surface(s) assume this repository"
    )))
}

/// Writes `content` to `path`, creating its parents.
fn write(path: &Path, content: &str) -> Result<(), HelperError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            HelperError::Usage(format!(
                "error: cannot create {}: {error}",
                parent.display()
            ))
        })?;
    }
    std::fs::write(path, content).map_err(|error| {
        HelperError::Usage(format!("error: cannot write {}: {error}", path.display()))
    })
}

/// The hermetic can-fail proof, over a synthetic tree at `work`.
fn self_test_in(work: &Path) -> Result<(), HelperError> {
    let leak = work.join("crates/demo/src/leak.rs");
    let fixture = "let repo = \"d-o-hub/do-harness\";\n";

    write(&leak, fixture)?;
    if scan(work).is_ok() {
        return Err(HelperError::Violation(
            "self-test: a hardcoded repository in a shipped source was NOT rejected".to_string(),
        ));
    }

    std::fs::remove_file(&leak).map_err(|error| {
        HelperError::Usage(format!("error: cannot remove {}: {error}", leak.display()))
    })?;
    write(&work.join("crates/demo/src/fixtures_tests.rs"), fixture)?;
    write(&work.join("crates/demo/src/tests/cases.rs"), fixture)?;
    if scan(work).is_err() {
        return Err(HelperError::Violation(
            "self-test: test code must be out of scope".to_string(),
        ));
    }

    std::fs::remove_dir_all(work.join("crates/demo/src")).map_err(|error| {
        HelperError::Usage(format!("error: cannot remove the fixture dir: {error}"))
    })?;
    write(
        &work.join("scripts/install.sh"),
        "REPO=\"${DO_HARNESS_REPO:-d-o-hub/do-harness}\"\n",
    )?;
    if scan(work).is_err() {
        return Err(HelperError::Violation(
            "self-test: an allowlisted identity surface must pass".to_string(),
        ));
    }

    std::fs::remove_file(work.join("scripts/install.sh")).map_err(|error| {
        HelperError::Usage(format!("error: cannot remove the install fixture: {error}"))
    })?;
    write(
        &work.join("scripts/derive.sh"),
        "repo=\"$(gh repo view --json nameWithOwner --jq .nameWithOwner)\"\n",
    )?;
    if scan(work).is_err() {
        return Err(HelperError::Violation(
            "self-test: a deriving surface must pass".to_string(),
        ));
    }
    Ok(())
}

/// Runs the self-test in a private temporary directory that is removed when
/// the guard drops, so a failed proof leaves nothing behind.
fn run_self_test() -> Result<(), HelperError> {
    let work = tempfile::Builder::new()
        .prefix("do-harness-repo-links-")
        .tempdir()
        .map_err(|error| {
            HelperError::Usage(format!("error: cannot create a scratch directory: {error}"))
        })?;
    self_test_in(work.path())?;
    println!(
        "check-repo-links: self-test passed (leak rejected, tests and identity surfaces allowed)"
    );
    Ok(())
}

/// Scans this checkout, or proves the scan both ways with `self_test`.
///
/// # Errors
///
/// `HelperError::Usage` when `root` is not a directory or a surface cannot be
/// read, and `HelperError::Violation` when a shipped surface names this
/// repository (or the self-test's can-fail proof does not hold).
pub fn run(root: &Path, self_test: bool) -> Result<(), HelperError> {
    if self_test {
        return run_self_test();
    }
    if !root.is_dir() {
        return Err(HelperError::Usage(format!(
            "error: {} is not a directory",
            root.display()
        )));
    }
    scan(root)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn shipped_sources_exclude_test_code() {
        assert!(is_shipped_source(
            "crates/do-harness/src/feedback/report.rs"
        ));
        assert!(is_shipped_source("crates/guardian-proxy/src/lib.rs"));
        assert!(is_shipped_source("crates/do-harness/src/helpers/tests.rs"));
        assert!(!is_shipped_source(
            "crates/do-harness/src/pr/waivers_tests.rs"
        ));
        assert!(!is_shipped_source(
            "crates/do-harness/src/mcp/tests/security.rs"
        ));
        assert!(!is_shipped_source("crates/do-harness/templates/AGENTS.md"));
        assert!(!is_shipped_source("scripts/install.sh"));
    }

    #[test]
    fn the_identity_allowlist_is_exact() {
        assert!(is_allowed("scripts/install.sh"));
        assert!(is_allowed("crates/do-harness/src/helpers/repo_links.rs"));
        assert!(is_allowed(
            "crates/do-harness/src/release/scaffold/render/chain.rs"
        ));
        assert!(!is_allowed("crates/do-harness/src/main.rs"));
        assert!(!is_allowed("scripts/install.sh.bak"));
    }

    #[test]
    fn mentioned_lines_are_numbered_as_grep_prints_them() {
        let content = "fn a() {}\n// d-o-hub/do-harness\nlet x = 1;\nlet r = \"d-o-hub\";\n";
        assert_eq!(
            mentioned_lines(content),
            vec![
                "  2:// d-o-hub/do-harness".to_string(),
                "  4:let r = \"d-o-hub\";".to_string()
            ]
        );
    }

    #[test]
    fn the_self_test_proves_both_directions() {
        let dir = tempfile::tempdir().expect("tempdir");
        self_test_in(dir.path()).expect("the self-test holds");
    }

    #[test]
    fn a_leak_in_a_shipped_surface_fails_the_scan() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            &dir.path().join("crates/demo/src/leak.rs"),
            "let repo = \"d-o-hub/do-harness\";\n",
        )
        .expect("write");
        let error = scan(dir.path()).expect_err("a leak must fail");
        assert!(
            error.to_string().contains("assume this repository"),
            "{error}"
        );
    }

    #[test]
    fn a_clean_tree_passes() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            &dir.path().join("crates/demo/src/derive.rs"),
            "let repo = \"acme/widget\";\n",
        )
        .expect("write");
        scan(dir.path()).expect("a clean tree passes");
    }
}
