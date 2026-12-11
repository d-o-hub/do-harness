//! `do-harness docs examples` — the documented-example gate as a native
//! command.
//!
//! Port of `scripts/docs.py examples --check` (#684). That entry point parsed
//! TOML through `tomllib`, scanned markers with a regex, and shelled out to this
//! checkout's `scripts/` before it could decide anything. The native command
//! uses the inventory already ported for `docs links`, parses the manifest with
//! `toml`, reads markers by hand, and runs each fixture through the binary
//! executing it.
//!
//! Exit codes follow the CLI contract: 0 every classified example is satisfied,
//! 1 a finding, 2 usage or environment (an unreadable policy or manifest, a
//! binary that cannot be located).

use std::fmt;
use std::path::{Path, PathBuf};

use super::blocks;
use super::manifest::{self, Manifest};
use super::marker::Classification;
use super::run as fixture_run;
use crate::docs_links::inventory::{self, InventoryError};

/// Where the fixture manifest lives, relative to the workspace root.
pub const MANIFEST: &str = "tests/fixtures/docs-examples/manifest.toml";

/// A `docs examples` run that must map to a specific exit code.
#[derive(Debug)]
pub enum ExamplesError {
    /// At least one example is unclassified, stale, failing, or unverified.
    Violation(String),
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for ExamplesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(message) | Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ExamplesError {}

impl From<InventoryError> for ExamplesError {
    fn from(error: InventoryError) -> Self {
        Self::Usage(error.0)
    }
}

/// Runs the whole check and reports it in the reference implementation's wording.
///
/// # Errors
///
/// [`ExamplesError::Violation`] when any example fails, and
/// [`ExamplesError::Usage`] when the policy, the manifest, or the binary cannot
/// be trusted.
pub fn run(root: &Path) -> Result<(), ExamplesError> {
    let contracts = root.join(crate::docs_links::command::DEFAULT_CONTRACTS);
    let inventory = inventory::discover(root, &contracts, true)?;
    let manifest =
        Manifest::load(&root.join(MANIFEST)).map_err(|error| ExamplesError::Usage(error.0))?;
    let binary = resolve_binary(root)?;
    let mut blocks = Vec::new();
    let mut errors = Vec::new();
    for document in &inventory.maintained {
        let path = root.join(&document.rel_path);
        let Ok(content) = std::fs::read_to_string(&path) else {
            errors.push(format!("{}: Failed to read file", document.rel_path));
            continue;
        };
        let (found, found_errors) = blocks::extract(&document.rel_path, &content);
        blocks.extend(found);
        errors.extend(found_errors);
    }
    if blocks.is_empty() {
        errors.push(
            "Empty example discovery: No classified examples found across maintained documents."
                .to_owned(),
        );
    }
    if !errors.is_empty() {
        return Err(ExamplesError::Violation(report(&errors)));
    }
    for block in &blocks {
        if let Err(message) = verify_block(root, &manifest, &binary, block) {
            errors.push(format!("{}:{}: {message}", block.file, block.line));
        }
    }
    if errors.is_empty() {
        println!(
            "Examples check OK: all documented examples and fixture contracts verified \
             ({} classified block(s)).",
            blocks.len()
        );
        Ok(())
    } else {
        Err(ExamplesError::Violation(report(&errors)))
    }
}

fn report(errors: &[String]) -> String {
    use std::fmt::Write as _;
    let mut text = errors.join("\n");
    let _ = write!(
        text,
        "\n\nExamples check FAILED: {} error(s) found.",
        errors.len()
    );
    text
}

fn verify_block(
    root: &Path,
    manifest: &Manifest,
    binary: &Path,
    block: &blocks::Block,
) -> Result<(), String> {
    match block.marker.classification {
        Classification::Illustrative | Classification::Historical => Ok(()),
        Classification::ParserCheckOnly => parser_check(block),
        Classification::Executable => execute(root, manifest, binary, block),
    }
}

fn parser_check(block: &blocks::Block) -> Result<(), String> {
    let parse_errors = |error: toml::de::Error| {
        format!(
            "Invalid syntax in parser-check-only block '{}': {error}",
            block.marker.id
        )
    };
    if block.lang == "toml"
        || block.code.contains("language =")
        || block.code.contains("[[sensors]]")
    {
        return toml::from_str::<toml::Value>(&block.code)
            .map(|_| ())
            .map_err(parse_errors);
    }
    let trimmed = block.code.trim_start();
    if block.lang == "json" || trimmed.starts_with('{') || trimmed.starts_with('[') {
        return serde_json::from_str::<serde_json::Value>(&block.code)
            .map(|_| ())
            .map_err(|error| {
                format!(
                    "Invalid syntax in parser-check-only block '{}': {error}",
                    block.marker.id
                )
            });
    }
    Ok(())
}

fn execute(
    root: &Path,
    manifest: &Manifest,
    binary: &Path,
    block: &blocks::Block,
) -> Result<(), String> {
    let fixture_id = &block.marker.fixture;
    let Some(fixture) = manifest.fixtures.get(fixture_id) else {
        return Err(format!(
            "Example '{}' references unknown fixture '{fixture_id}' in manifest",
            block.marker.id
        ));
    };
    if Manifest::skips_this_host(fixture) {
        let platforms = fixture.platforms.clone().unwrap_or_default().join(", ");
        println!(
            "{}:{}: {}: fixture '{fixture_id}' is declared for {platforms}; skipped on {}",
            block.file,
            block.line,
            block.marker.id,
            manifest::host_platform()
        );
        return Ok(());
    }
    if fixture.kind.as_deref() == Some("installer") {
        return fixture_run::run_installer(root, binary);
    }
    if !fixture.displayed_command.trim().is_empty() {
        let expected = normalize_whitespace(&fixture.displayed_command);
        let actual = normalize_whitespace(&block.code);
        if expected != actual {
            return Err(format!(
                "Stale displayed command for example '{}'.\n  Expected: {}\n  Found:    {}",
                block.marker.id,
                fixture.displayed_command.trim(),
                block.code.trim()
            ));
        }
    }
    let scratch =
        tempfile::tempdir().map_err(|error| format!("Cannot create a scratch dir: {error}"))?;
    let home = scratch.path().join("home");
    let work = scratch.path().join("work");
    std::fs::create_dir_all(&home).map_err(|error| format!("Cannot create HOME: {error}"))?;
    std::fs::create_dir_all(&work)
        .map_err(|error| format!("Cannot create the work dir: {error}"))?;
    fixture_run::run_fixture(binary, fixture, &work, &home)
        .map_err(|error| format!("Example '{}': {error}", block.marker.id))
}

/// The reference implementation's comparison: strip each line, drop blanks.
fn normalize_whitespace(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The binary under test, resolved the way this repository resolves it
/// everywhere else (managed hooks, the pr-triage scripts): `DO_HARNESS_BIN`,
/// then the workspace build (`target/release`, then `target/debug`), then
/// `PATH`.
///
/// The alternative — asking the process for its own executable path — is both a
/// static-analysis finding and the wrong question: what the fixtures must
/// re-enter is the binary this workspace builds and pins, and the sensor pins it
/// with `DO_HARNESS_BIN` so the gate never runs an installed copy by accident.
///
/// `PATH` comes last for the same reason: an installed `do-harness` from an
/// earlier release is exactly the stale grader the fixtures exist to catch, and
/// preferring it made `docs examples` compare this workspace's version against a
/// binary that predates it (#795).
fn resolve_binary(root: &Path) -> Result<PathBuf, ExamplesError> {
    resolve_binary_with(root, std::env::var_os("DO_HARNESS_BIN").map(PathBuf::from))
}

/// Testable resolution core: `configured` stands in for `$DO_HARNESS_BIN`, so
/// the anchoring rule is provable without mutating the process environment.
pub(super) fn resolve_binary_with(
    root: &Path,
    configured: Option<PathBuf>,
) -> Result<PathBuf, ExamplesError> {
    resolve_binary_from(root, configured, std::env::var_os("PATH"))
}

/// The same resolution with the search path injected, so the precedence between
/// a workspace build and an installed copy is provable without touching the
/// process environment.
pub(super) fn resolve_binary_from(
    root: &Path,
    configured: Option<PathBuf>,
    path_env: Option<std::ffi::OsString>,
) -> Result<PathBuf, ExamplesError> {
    if let Some(configured) = configured {
        if !configured.as_os_str().is_empty() {
            let path = anchored(root, &configured);
            if path.is_file() {
                return Ok(path);
            }
            return Err(ExamplesError::Usage(format!(
                "DO_HARNESS_BIN names {} which is not a file (resolved to {})",
                configured.display(),
                path.display()
            )));
        }
    }
    let name = if cfg!(windows) {
        "do-harness.exe"
    } else {
        "do-harness"
    };
    for profile in ["release", "debug"] {
        let candidate = root.join("target").join(profile).join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Some(path) = path_env {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(ExamplesError::Usage(
        "do-harness binary not found via DO_HARNESS_BIN, target/{release,debug}, or PATH; \
         build it or set DO_HARNESS_BIN"
            .to_owned(),
    ))
}

/// Anchors a configured binary path at the project root.
///
/// Every fixture runs in its own temporary directory, so a workspace-relative
/// `DO_HARNESS_BIN` — the `target/release/do-harness` form this repository
/// documents for hooks and the `pr-triage` scripts — would otherwise be
/// resolved against the fixture's working directory and fail with `ENOENT`
/// (`no such file or directory`) despite naming a binary that exists. An
/// absolute value is returned unchanged, and a relative `root` is anchored at
/// the process working directory first so the result is always absolute.
fn anchored(root: &Path, configured: &Path) -> PathBuf {
    if configured.is_absolute() {
        return configured.to_path_buf();
    }
    let anchored_root = if root.is_absolute() {
        root.to_path_buf()
    } else {
        std::env::current_dir().map_or_else(|_| root.to_path_buf(), |cwd| cwd.join(root))
    };
    anchored_root.join(configured)
}
