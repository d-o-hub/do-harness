//! `do-harness invariants check` — the decision record guards its own claims.
//!
//! Port of `scripts/check-invariants.sh` (#798, part of #684). The
//! `DecisionHeader` schema is validated only inside `seed`/`init`, and a
//! structural JSON parse accepts any well-formed array, so a stale or
//! hand-edited entry could sit in `plans/invariants.json` unnoticed — in the
//! one record that tells every other decision where its sensor lives. Three
//! claims are checked, all of them re-derivable from the tree:
//!
//! 1. the record is a JSON array of decision headers carrying non-empty
//!    `invariant`, `rationale`, `sensor`, and `category` strings;
//! 2. every `…/scripts/<name>.sh|.py` path a `sensor` field names exists,
//!    resolving from the workspace root (both `scripts/x.sh` and
//!    `.agents/skills/<skill>/scripts/y.py` appear in the record);
//! 3. no two entries repeat the same `invariant` text.
//!
//! Deliberately not checked: whether a decision is still *true*. That is the
//! owning epic's reviewed evidence, not something a hermetic read can answer.
//!
//! The command is a native subcommand rather than a `bash` + `python3` wrapper
//! because the gate that guards the decision record has to run wherever the
//! harness runs, Windows included. Exit codes follow the CLI contract: 0 for a
//! verified record, 1 for findings, 2 for usage.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::cli::InvariantsAction;
use crate::report::Format;

/// The decision record, relative to the workspace root.
pub const RECORD: &str = "plans/invariants.json";

/// The fields every decision header must state.
const REQUIRED_FIELDS: [&str; 4] = ["invariant", "rationale", "sensor", "category"];

/// The floor a `sensor`-named script path starts with.
const SCRIPTS_DIR: &str = "scripts/";

/// How many characters one path component and its separator add.
const SLASH_LEN: usize = 1;

/// The suffix a referenced script must end with, shell or Python.
const SCRIPT_SUFFIXES: [&str; 2] = [".sh", ".py"];

/// One rejected claim about the record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// Zero-based index of the offending entry, when one entry is at fault.
    pub entry: Option<usize>,
    /// The message `FAIL: ` prefixes.
    pub message: String,
}

/// The result of one `invariants check` run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// How many headers the record contains.
    pub entries: usize,
    /// The rejected claims, in record order.
    pub findings: Vec<Finding>,
    /// `findings.len()`, carried so a JSON reader needs no second pass.
    pub findings_count: usize,
}

/// An `invariants check` run that must map to a specific exit code.
#[derive(Debug)]
pub enum InvariantsError {
    /// A finding against the record: exit 1.
    Violation(String),
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for InvariantsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(message) | Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for InvariantsError {}

/// Routes the `invariants` subcommand, mapping a finding to exit 1 and a
/// usage error to exit 2.
///
/// # Errors
///
/// [`crate::CliError`] carrying the classification the CLI prints.
pub fn dispatch(root: &Path, action: &InvariantsAction) -> Result<(), crate::CliError> {
    match action {
        InvariantsAction::Check { format } => run(root, *format).map_err(|error| match error {
            InvariantsError::Violation(message) => {
                crate::CliError::Verify(anyhow::anyhow!(message))
            }
            InvariantsError::Usage(message) => crate::CliError::Usage(anyhow::anyhow!(message)),
        }),
    }
}

/// Runs the check and reports it in the reference implementation's wording.
///
/// # Errors
///
/// [`InvariantsError::Violation`] when the record fails a rule, and
/// [`InvariantsError::Usage`] when the report cannot be rendered.
pub fn run(root: &Path, format: Format) -> Result<(), InvariantsError> {
    let report = check(root);
    match format {
        Format::Json => {
            let body = crate::report::json_pretty(&report)
                .map_err(|error| InvariantsError::Usage(error.to_string()))?;
            println!("{body}");
        }
        Format::Text => {
            for finding in &report.findings {
                println!("FAIL: {}", finding.message);
            }
            if report.findings.is_empty() {
                println!(
                    "check-invariants OK: {} decision header(s) verified.",
                    report.entries
                );
            }
        }
    }
    if report.findings.is_empty() {
        Ok(())
    } else {
        Err(InvariantsError::Violation(format!(
            "{} decision record finding(s)",
            report.findings_count
        )))
    }
}

/// Reads the record and evaluates every rule against the tree.
#[must_use]
pub fn check(root: &Path) -> Report {
    let body = match std::fs::read_to_string(root.join(RECORD)) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return failed(format!("{RECORD} does not exist"));
        }
        Err(error) => {
            return failed(format!("{RECORD} cannot be read: {error}"));
        }
    };

    let parsed: Value = match serde_json::from_str(&body) {
        Ok(parsed) => parsed,
        Err(error) => {
            return failed(format!("{RECORD} is not valid JSON: {error}"));
        }
    };

    let Value::Array(entries) = parsed else {
        return failed(format!("{RECORD} must be a JSON array of decision headers"));
    };

    let mut findings = Vec::new();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();

    for (index, entry) in entries.iter().enumerate() {
        let Value::Object(fields) = entry else {
            findings.push(entry_finding(
                index,
                format!("{RECORD}[{index}] is not an object"),
            ));
            continue;
        };

        for field in REQUIRED_FIELDS {
            let stated = fields
                .get(field)
                .and_then(Value::as_str)
                .is_some_and(|value| !value.trim().is_empty());
            if !stated {
                findings.push(entry_finding(
                    index,
                    format!("{RECORD}[{index}] has an empty or missing `{field}` field"),
                ));
            }
        }

        if let Some(invariant) = fields.get("invariant").and_then(Value::as_str) {
            if let Some(first) = seen.get(invariant).copied() {
                findings.push(entry_finding(
                    index,
                    format!(
                        "{RECORD} repeats invariant text at entries {first} and {index}: {invariant:?}"
                    ),
                ));
            } else {
                seen.insert(invariant, index);
            }
        }

        if let Some(sensor) = fields.get("sensor").and_then(Value::as_str) {
            findings.extend(missing_scripts(root, index, sensor));
        }
    }

    Report {
        entries: entries.len(),
        findings_count: findings.len(),
        findings,
    }
}

/// Every `scripts/<name>.sh|.py` path `sensor` names that the tree lacks.
fn missing_scripts(root: &Path, index: usize, sensor: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    for reference in script_references(sensor) {
        if reference.contains("..") {
            continue;
        }
        if !root.join(&reference).exists() {
            findings.push(entry_finding(
                index,
                format!(
                    "{RECORD}[{index}] references missing script `{reference}` (sensor: {sensor:?})"
                ),
            ));
        }
    }
    findings
}

/// A report whose single finding is about the record as a whole.
fn failed(message: String) -> Report {
    Report {
        entries: 0,
        findings: vec![Finding {
            entry: None,
            message,
        }],
        findings_count: 1,
    }
}

/// A finding about one entry.
fn entry_finding(index: usize, message: String) -> Finding {
    Finding {
        entry: Some(index),
        message,
    }
}

/// The script paths one `sensor` field names, leftmost match first.
///
/// The reference implementation is the regular expression
/// `(?:[A-Za-z0-9_.-]+/)*scripts/[A-Za-z0-9_.-]+\.(?:sh|py)`, scanned over the
/// maximal runs of path characters: leading components are optional and
/// greedy, so `a/scripts/b.sh` matches whole and `scripts/README.md` matches
/// nothing. Reproduced without a regex dependency because the scan is the only
/// place the record's prose is read as paths.
#[must_use]
pub fn script_references(text: &str) -> Vec<String> {
    let mut references = Vec::new();
    for run in path_runs(text) {
        let mut start = 0;
        while start < run.len() {
            match reference_at(run, start) {
                Some(end) => {
                    references.push(run[start..end].to_owned());
                    start = end;
                }
                // The runs are ASCII by construction, so byte stepping cannot
                // split a character.
                None => start += 1,
            }
        }
    }
    references
}

/// The end offset of the reference the pattern would match at `start`.
fn reference_at(run: &str, start: usize) -> Option<usize> {
    let mut chain_ends = vec![start];
    let mut cursor = start;
    while let Some(slash) = run[cursor..].find('/') {
        if slash == 0 {
            break;
        }
        cursor += slash + SLASH_LEN;
        chain_ends.push(cursor);
    }

    // The leading `(?:component/)*` is greedy, so the longest chain wins.
    for &chain_end in chain_ends.iter().rev() {
        let Some(tail) = run[chain_end..].strip_prefix(SCRIPTS_DIR) else {
            continue;
        };
        if let Some(name_len) = script_name_len(tail) {
            return Some(chain_end + SCRIPTS_DIR.len() + name_len);
        }
    }
    None
}

/// The length of the longest `name.sh`/`name.py` prefix of `tail`.
fn script_name_len(tail: &str) -> Option<usize> {
    let bytes = tail.as_bytes();
    for index in (1..bytes.len()).rev() {
        let rest = &bytes[index..];
        if let Some(suffix) = SCRIPT_SUFFIXES
            .iter()
            .find(|suffix| rest.starts_with(suffix.as_bytes()))
        {
            return Some(index + suffix.len());
        }
    }
    None
}

/// The maximal runs of path characters in `text`.
fn path_runs(text: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut start: Option<usize> = None;
    for (offset, character) in text.char_indices() {
        if is_path_char(character) {
            start.get_or_insert(offset);
        } else if let Some(begin) = start.take() {
            runs.push(&text[begin..offset]);
        }
    }
    if let Some(begin) = start {
        runs.push(&text[begin..]);
    }
    runs
}

/// Whether `character` belongs to the path alphabet the pattern scans.
fn is_path_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '/' | '-')
}

#[cfg(test)]
mod tests;
