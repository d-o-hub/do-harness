//! `do-harness helpers magic-numbers`: numeric literals must be named
//! constants, natively.
//!
//! Port of `scripts/check_magic_numbers.py` (#800), which was the executable
//! half of AGENTS.md section 5 ("Named constants over magic numbers"). A
//! literal whose meaning a reader cannot recover — a window, a threshold, a
//! duration, a retry count, a file mode — is a finding unless it is one of the
//! conventional values (`0`, `1`, `2` and their float forms) or an initializer
//! on a `const`/`static` declaration line, where a value earns its name.
//!
//! The port is deliberately line-oriented, not a Rust parser: the reference
//! scanner's exact notion of "inside a comment, string, raw string, char
//! literal, or attribute span" is what produces the blessed findings count, so
//! a tokenizer that is merely cleaner would change the ratchet. The
//! classification lives in [`scanner`], whose `[tests]` cover every rule in
//! both directions; the port was proven by running both implementations over
//! this tree with an empty diff (`--limit 0`).
//!
//! Exit contract, identical to the script: findings are reported, not fixed, so
//! a successful scan exits 0 however many findings it counted — the blessed
//! `FINDINGS:` ratchet in `plans/baselines.json` decides. A usage or
//! environment failure exits 2 and prints no `FINDINGS:` line, so a discovery
//! failure can never read as a metric verdict.

use std::path::{Path, PathBuf};

use crate::helpers::HelperError;

use scanner::findings_in;

/// Findings printed before the report switches to a count: a
/// several-thousand-finding baseline must not flood a CI log, and the ratchet
/// reads `FINDINGS`.
const PRINT_LIMIT: usize = 25;

/// Directories whose Rust sources are not this repository's to police.
const PRUNED_DIRS: [&str; 5] = ["target", ".git", ".do-harness", "node_modules", "vendor"];

/// One finding: the literal and the line it sits on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// 1-based line number.
    pub line: usize,
    /// The literal token, exactly as the reference scanner prints it.
    pub literal: String,
}

/// Scans `root` and prints `file:line: literal` findings plus the `FINDINGS:`
/// marker.
///
/// # Errors
///
/// `HelperError::Usage` when the root is not a directory or a source file
/// cannot be read; the reference script raised an unhandled error for the same
/// conditions and printed no count.
pub fn run(root: &Path, limit: Option<usize>) -> Result<(), HelperError> {
    if !root.is_dir() {
        return Err(HelperError::Usage(format!(
            "error: {} is not a directory",
            root.display()
        )));
    }

    let limit = limit.unwrap_or(PRINT_LIMIT);
    let mut total = 0usize;
    let mut printed = 0usize;
    let mut lines: Vec<String> = Vec::new();

    for path in rust_sources(root)? {
        let source = std::fs::read_to_string(&path).map_err(|error| {
            HelperError::Usage(format!("error: cannot read {}: {error}", path.display()))
        })?;
        let hits = findings_in(&source);
        if hits.is_empty() {
            continue;
        }
        let relative = path.strip_prefix(root).unwrap_or(&path);
        for hit in &hits {
            if limit == 0 || printed < limit {
                lines.push(format!(
                    "{}:{}: {}",
                    relative.display(),
                    hit.line,
                    hit.literal
                ));
                printed += 1;
            }
        }
        total += hits.len();
    }

    if limit != 0 && total > printed {
        lines.push(format!(
            "... {} more (see plans/baselines.json for the ceiling)",
            total - printed
        ));
    }
    lines.push(format!("FINDINGS: {total}"));
    println!("{}", lines.join("\n"));
    Ok(())
}

/// Every `*.rs` under `root`, pruned and deterministically ordered.
fn rust_sources(root: &Path) -> Result<Vec<PathBuf>, HelperError> {
    let mut found = Vec::new();
    collect_sources(root, &mut found)?;
    found.sort_by_key(|path| relative_parts(root, path));
    Ok(found)
}

/// Path components, because `pathlib` orders paths component-wise: a
/// directory's contents sort before a sibling file whose name extends the
/// directory name (`repo_eval/tests.rs` before `repo_eval.rs`).
fn relative_parts(root: &Path, path: &Path) -> Vec<String> {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect()
}

fn collect_sources(directory: &Path, found: &mut Vec<PathBuf>) -> Result<(), HelperError> {
    let entries = std::fs::read_dir(directory).map_err(|error| {
        HelperError::Usage(format!(
            "error: cannot read directory {}: {error}",
            directory.display()
        ))
    })?;
    let mut children = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            HelperError::Usage(format!(
                "error: cannot read directory {}: {error}",
                directory.display()
            ))
        })?;
        children.push(entry);
    }
    children.sort_by_key(std::fs::DirEntry::file_name);

    for entry in children {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            let name = entry.file_name();
            if PRUNED_DIRS
                .iter()
                .any(|pruned| name.to_string_lossy() == *pruned)
            {
                continue;
            }
            collect_sources(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

mod scanner;

#[cfg(test)]
#[path = "magic_numbers_tests.rs"]
mod tests;
