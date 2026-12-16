//! `do-harness loc`: line-of-code state for the 500-LOC invariant.
//!
//! The ceiling is enforced by `scripts/check-loc.sh`, a sensor that only fires
//! after code exists. This command is the feedforward half: it reports each
//! file's distance to the ceiling and how much of it is fixtures, so the
//! question "is this file about to become a problem, and where do I cut it?"
//! is answerable without running the sensor or reading the file.
//!
//! Scope matches the sensors: every `.rs` file under `<root>/crates` and
//! `<root>/src`, minus `target/`, which together cover this workspace and the
//! single-crate layout `init` scaffolds. The thresholds are duplicated from the
//! script deliberately — [`MAX_LINES`] and [`WARN_THRESHOLD`] are the same
//! numbers the shell sensor uses, and a change to one must be made in both.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::report::Format;

mod scope;

#[allow(unused_imports)]
pub use scope::{LocScope, PRUNE_NAMES, parse_exts, parse_roots, parse_sensor_argv};

/// Hard per-file ceiling, matching `MAX` in `scripts/check-loc.sh`.
pub const MAX_LINES: usize = 500;

/// Decomposition threshold, matching `THRESHOLD` in `scripts/check-loc.sh`.
pub const WARN_THRESHOLD: usize = 450;

/// Band a file's line count falls into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LocStatus {
    /// Below the decomposition threshold.
    Ok,
    /// At or above the threshold but at or below the ceiling.
    Warn,
    /// Above the ceiling: the sensor fails.
    Fail,
}

impl LocStatus {
    /// Classifies a line count, where the ceiling itself still counts as OK.
    #[must_use]
    fn of(lines: usize) -> Self {
        if lines > MAX_LINES {
            Self::Fail
        } else if lines >= WARN_THRESHOLD {
            Self::Warn
        } else {
            Self::Ok
        }
    }
}

/// Measured size of one Rust source file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileLocInfo {
    /// Repository-relative path with forward slashes.
    pub path: String,
    /// Total line count.
    pub lines: usize,
    /// Ceiling this count is measured against.
    pub max: usize,
    /// Production lines before the inline `#[cfg(test)]` module, when present.
    pub code_lines: Option<usize>,
    /// Fixture lines from the `#[cfg(test)]` marker to EOF, when present.
    pub test_lines: Option<usize>,
    /// Band derived from `lines`.
    pub status: LocStatus,
    /// Whether the path matches the caller's test-file classification, which
    /// keeps a large fixture module out of the ceiling gate.
    pub test_file: bool,
}

/// Uppercase band label used in text output.
#[must_use]
fn status_label(status: LocStatus) -> &'static str {
    match status {
        LocStatus::Ok => "OK",
        LocStatus::Warn => "WARN",
        LocStatus::Fail => "FAIL",
    }
}

/// Returns the 1-based line of the first `#[cfg(test)]` marker in `text`.
///
/// Matches the shell sensor's pattern (`^[[:space:]]*#\[cfg\(test\)\]`), so
/// the Rust and shell code/test splits agree on the same file.
#[must_use]
pub fn test_marker_line(text: &str) -> Option<usize> {
    text.lines()
        .position(|line| line.trim_start().starts_with("#[cfg(test)]"))
        .map(|index| index + 1)
}

/// Measures source text that was already read, using `display` as its path.
///
/// Lines are counted as `text.lines().count()`, which equals `wc -l` for the
/// newline-terminated sources `cargo fmt` guarantees and never undercounts the
/// sensor's number otherwise.
#[must_use]
pub fn measure_text(display: String, text: &str) -> FileLocInfo {
    let lines = text.lines().count();
    let (code_lines, test_lines) = match test_marker_line(text) {
        Some(marker) => {
            let code = marker - 1;
            (Some(code), Some(lines - code))
        }
        None => (None, None),
    };
    FileLocInfo {
        path: display,
        lines,
        max: MAX_LINES,
        code_lines,
        test_lines,
        status: LocStatus::of(lines),
        test_file: false,
    }
}

/// Repository-relative display path with forward slashes.
#[must_use]
pub fn display_path(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Reads and measures one file.
///
/// # Errors
///
/// Returns an error when the file cannot be read as UTF-8 text.
pub fn measure(root: &Path, file: &Path) -> Result<FileLocInfo> {
    let text = std::fs::read_to_string(file)
        .with_context(|| format!("failed to read {}", file.display()))?;
    Ok(measure_text(display_path(root, file), &text))
}

/// Directories the default Rust LOC invariant covers, relative to the workspace root.
pub const SCOPE_DIRS: [&str; 2] = ["crates", "src"];

/// True when `file` lies inside a directory [`scan`] default measures.
///
/// Callers that mutate or index Rust sources use this so they accept exactly
/// the files the sensors can fail on: the workspace layout (`crates/`) and the
/// single-crate layout `init` scaffolds (`src/`).
#[must_use]
pub fn in_scope(root: &Path, file: &Path) -> bool {
    SCOPE_DIRS
        .iter()
        .any(|dir| file.starts_with(root.join(dir)))
}

/// Recursively collects source files under `dir` matching `exts`, skipping `PRUNE_NAMES`.
pub fn collect_source_files(dir: &Path, exts: &[String], out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if let Some(name) = entry.file_name().to_str() {
                if PRUNE_NAMES.contains(&name) {
                    continue;
                }
            }
            collect_source_files(&path, exts, out);
        } else if kind.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if exts.iter().any(|target| target.eq_ignore_ascii_case(ext)) {
                    out.push(path);
                }
            }
        }
    }
}

/// Measures source files matching `scope` under `<root>`.
///
/// A scan of the *default* roots that finds nothing is not an error: the
/// defaults describe this workspace's layout, and a repository laid out
/// differently (a polyglot tree whose sources live in `cli/`, `web/`, or
/// `scripts/`) has no matching file there while being perfectly healthy. It
/// returns an empty measurement, and the caller decides what an empty scan
/// means for the gate it implements. Explicit roots are a claim that sources
/// live there, so an empty explicit scan stays an error.
///
/// # Errors
///
/// Returns an error when explicit roots do not exist, when an explicit scan
/// finds no source files, or when a file cannot be read.
pub fn scan(root: &Path, scope: &LocScope) -> Result<Vec<FileLocInfo>> {
    if scope.roots_explicit {
        for dir in &scope.roots {
            let base = root.join(dir);
            if !base.is_dir() {
                bail!("--root {dir} does not exist under {}", root.display());
            }
        }
    }

    let mut files = Vec::new();
    for dir in &scope.roots {
        let base = root.join(dir);
        if base.is_dir() {
            collect_source_files(&base, &scope.exts, &mut files);
        }
    }

    if files.is_empty() {
        if !scope.roots_explicit {
            return Ok(Vec::new());
        }
        bail!(
            "no source files matching extension(s) ({}) under {}; pass explicit file/directory paths or use --root / --ext",
            scope.exts.join(", "),
            scope.roots_summary(root)
        );
    }
    files.sort();
    files.dedup();
    files.iter().map(|file| measure(root, file)).collect()
}

/// Measures explicitly named files and directories, in path order.
///
/// # Errors
///
/// Returns an error for a path that does not exist, or a directory holding no
/// matching source files.
pub fn collect_paths(root: &Path, paths: &[PathBuf], exts: &[String]) -> Result<Vec<FileLocInfo>> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut found = Vec::new();
            collect_source_files(path, exts, &mut found);
            if found.is_empty() {
                bail!(
                    "no files matching extension(s) ({}) under {}",
                    exts.join(", "),
                    path.display()
                );
            }
            files.extend(found);
        } else if path.is_file() {
            files.push(path.clone());
        } else {
            bail!("no such file or directory: {}", path.display());
        }
    }
    files.sort();
    files.dedup();
    files.iter().map(|file| measure(root, file)).collect()
}

/// The scope knobs one `loc` invocation carries.
///
/// Grouped rather than passed as seven positional slices, so a caller cannot
/// swap the roots and the extensions without the compiler noticing.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScopeArgs<'a> {
    /// `--dir` values (repeatable, comma-separated).
    pub roots: &'a [String],
    /// `--ext` values (repeatable, comma-separated).
    pub exts: &'a [String],
    /// `--test-globs` values; empty means the conventional test paths.
    pub test_globs: &'a [String],
    /// Explicit files or directories to measure instead of scanning.
    pub paths: &'a [PathBuf],
}

/// Conventional test paths the ceiling does not gate.
///
/// These are the classes `scripts/check-loc.sh` reported as non-blocking
/// (`tests/`, `*/tests/`, `*_test.*`, `*_tests.*`, `*/tests.*`), so switching the
/// sensor to the native command cannot turn a passing gate into failures.
pub const DEFAULT_TEST_GLOBS: [&str; 5] = [
    "tests/**",
    "**/tests/**",
    "**/*_test.*",
    "**/*_tests.*",
    "**/tests.*",
];

/// Compiled test-file matchers for a run; an explicit empty `--test-globs`
/// disables the classification.
#[must_use]
fn test_matchers(cli_test_globs: &[String]) -> Vec<globset::GlobMatcher> {
    let patterns: Vec<String> = if cli_test_globs.is_empty() {
        DEFAULT_TEST_GLOBS
            .iter()
            .map(|pattern| (*pattern).to_owned())
            .collect()
    } else {
        crate::loc::scope::parse_roots(cli_test_globs)
    };
    patterns
        .iter()
        .filter_map(|pattern| {
            globset::GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .ok()
        })
        .map(|glob| glob.compile_matcher())
        .collect()
}

/// What one `loc` run measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocOutcome {
    /// Files measured, after scope resolution.
    pub scanned: usize,
    /// Measured files above the ceiling, before any `--warn` filtering.
    pub over_limit: usize,
}

/// The `--strict` verdict for one run, or `None` when the gate is satisfied.
///
/// Two failures share the exit code: a measured file over the ceiling, and a
/// scan that measured nothing at all. The second is not a vacuous corner case
/// but the ordinary way this gate silently stops gating — default roots that
/// describe another layout, a mistyped `--ext`, an adopter's `when-changed`
/// that never selects it — so it fails closed with a message that names the
/// remedy rather than a green run over an empty inventory.
#[must_use]
pub fn gate_failure(outcome: LocOutcome, strict: bool) -> Option<String> {
    if !strict {
        return None;
    }
    if outcome.scanned == 0 {
        return Some(
            "loc measured no source files, so the ceiling gate proved nothing; pass --dir/--ext or explicit paths for a tree laid out differently"
                .to_owned(),
        );
    }
    (outcome.over_limit > 0).then(|| {
        format!(
            "{} file(s) exceed the {MAX_LINES}-line ceiling",
            outcome.over_limit
        )
    })
}

/// Runs `do-harness loc`.
///
/// The command reports by default: it never fails on an over-limit file, so a
/// query loop keeps working, and a default scope that matches no file is a
/// report too — the empty scan is printed with `FINDINGS: 0` rather than
/// failing a repository whose sources simply live elsewhere. `--strict` turns
/// the report into the ceiling gate; the caller fails on a non-zero
/// [`LocOutcome::over_limit`], or on [`LocOutcome::scanned`] being zero, because
/// a gate that measured nothing has not proved anything. That is how the `loc`
/// sensor runs it: natively, so no POSIX shell is needed on any host. With no
/// arguments it measures the whole workspace scope; with `--warn` it narrows to
/// the decomposition band, and with explicit paths it reports exactly those.
///
/// # Errors
///
/// Returns an error when the scope cannot be read (see [`scan`] and
/// [`collect_paths`]).
pub fn run(
    root: &Path,
    config_path: Option<&Path>,
    format: Format,
    warn_only: bool,
    args: &ScopeArgs<'_>,
) -> Result<LocOutcome> {
    let scope = LocScope::resolve(root, config_path, args.roots, args.exts);
    let all = if args.paths.is_empty() {
        scan(root, &scope)?
    } else {
        collect_paths(root, args.paths, &scope.exts)?
    };
    let matchers = test_matchers(args.test_globs);
    let all: Vec<FileLocInfo> = all
        .into_iter()
        .map(|mut info| {
            info.test_file = matchers.iter().any(|matcher| matcher.is_match(&info.path));
            info
        })
        .collect();
    let scanned = all.len();
    let over_limit = all
        .iter()
        .filter(|info| info.status == LocStatus::Fail && !info.test_file)
        .count();
    let mut infos = all;
    if warn_only {
        infos.retain(|info| info.status != LocStatus::Ok);
    }
    infos.sort_by(|a, b| b.lines.cmp(&a.lines).then_with(|| a.path.cmp(&b.path)));

    match format {
        Format::Text => {
            for info in &infos {
                let split = match (info.code_lines, info.test_lines) {
                    (Some(code), Some(test)) => format!("  [code={code} test={test}]"),
                    _ => String::new(),
                };
                let band = if info.test_file {
                    // A test file is reported but not gated: the ceiling covers
                    // production sources, and the classification the shell
                    // sensor used was otherwise inexpressible (#858).
                    "TEST"
                } else {
                    status_label(info.status)
                };
                println!("{}  {}/{}  {band}{split}", info.path, info.lines, info.max);
            }
            if scanned == 0 {
                println!(
                    "no source files matching extension(s) ({}) under {}; nothing to measure (pass --dir/--ext or explicit paths to scope the scan)",
                    scope.exts.join(", "),
                    scope.roots_summary(root)
                );
            } else if warn_only && infos.is_empty() {
                println!("OK: no file at or above {WARN_THRESHOLD} lines ({scanned} scanned).");
            }
            // The ratchet reads this marker; keep it on the text format only so
            // `--format json` stays one parseable value.
            println!("FINDINGS: {over_limit}");
        }
        Format::Json => println!("{}", serde_json::to_string(&infos)?),
    }
    Ok(LocOutcome {
        scanned,
        over_limit,
    })
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
