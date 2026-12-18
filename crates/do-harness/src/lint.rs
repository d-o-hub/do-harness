//! `do-harness lint`: the feedforward-guide linter.
//!
//! `verify` proves the feedback layer (sensors). `AGENTS.md` and the skills are
//! the feedforward layer, and nothing validated them: a routing section could
//! name a skill that does not exist, two layered contracts could repeat the
//! same instruction, and a skill could claim a check no sensor runs. This
//! command reads the guide layer and reports those defects without executing
//! anything.
//!
//! Exit codes: `0` when clean or within the warning budget, `1` when any error
//! is reported or the warnings exceed the budget the caller set, and `2` for a
//! usage or configuration failure (including a missing `AGENTS.md`, which means
//! the command was pointed at the wrong root).
//!
//! A skill that a routing table declares (`.agents/skills/skill-rules.json`) is
//! reported as `info`: the routing is where that skill is exercised, so "no
//! sensor names this skill" would be an unactionable warning for an instruction
//! an agent follows rather than a check a sensor runs.

use std::path::Path;

use anyhow::Result;
use serde::Serialize;

use crate::CliError;
use crate::config;
use crate::report::Format;

mod budget;
mod guides;

use budget::GuideMeasurement;
use guides::{SKILLS_ROOT, broken_skill_references, guides};

/// One diagnostic from the guide layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    /// `error` | `warning`.
    pub severity: &'static str,
    /// Stable machine-readable code.
    pub code: &'static str,
    /// File the finding lives in, relative to the workspace root.
    pub path: String,
    /// 1-based line number, or `0` for a file-level finding.
    pub line: usize,
    /// Human-readable explanation.
    pub message: String,
}

impl Diagnostic {
    fn error(code: &'static str, path: &Path, line: usize, message: String) -> Self {
        Self {
            severity: "error",
            code,
            path: path.display().to_string(),
            line,
            message,
        }
    }

    fn warning(code: &'static str, path: &Path, line: usize, message: String) -> Self {
        Self {
            severity: "warning",
            code,
            path: path.display().to_string(),
            line,
            message,
        }
    }

    fn info(code: &'static str, path: &Path, line: usize, message: String) -> Self {
        Self {
            severity: "info",
            code,
            path: path.display().to_string(),
            line,
            message,
        }
    }

    fn is_error(&self) -> bool {
        self.severity == "error"
    }

    fn is_info(&self) -> bool {
        self.severity == "info"
    }
}

/// The diagnostic codes a run can report, in report order. `--only` accepts
/// exactly these, so a typo cannot silently select nothing and pass.
pub const CODES: [&str; 6] = [
    "broken-skill-reference",
    "skill-without-contract",
    "duplicate-instruction",
    "skill-without-sensor",
    "skill-routed-only",
    "guide-over-budget",
];

/// What a run may narrow or gate on.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Report only these diagnostic codes (`--only`); empty means every code.
    pub only: Vec<String>,
    /// Fail when the warning count exceeds this (`--max-warnings`).
    pub max_warnings: Option<usize>,
    /// Fail on any warning (`--strict`).
    pub strict: bool,
}

/// The machine-readable lint report (`--format json`).
#[derive(Debug, Clone, Serialize)]
pub struct LintReport {
    /// Workspace root the lint read.
    pub root: String,
    /// Every finding, in file/line order.
    pub diagnostics: Vec<Diagnostic>,
    /// Count of `severity == "error"` findings.
    pub errors: usize,
    /// Count of `severity == "warning"` findings.
    pub warnings: usize,
    /// Count of `severity == "info"` findings (routed skills, never a verdict).
    pub infos: usize,
    /// The warning budget this run was gated on, when the caller set one.
    pub max_warnings: Option<usize>,
    /// The instruction payload each guide file costs, whether or not a budget
    /// is declared. Reported so an adopter can size a budget from evidence.
    pub guides: Vec<GuideMeasurement>,
    /// The declared instruction budget this run was gated on, when the
    /// configuration sets one.
    pub budget_bytes: Option<usize>,
    /// True when the run is within its error and warning budgets.
    pub ok: bool,
}

/// Runs `do-harness lint`.
///
/// # Errors
///
/// Returns a usage error when the root has no `AGENTS.md`, and a config error
/// when `do-harness.toml` cannot be read.
pub async fn run(
    root: &Path,
    format: Format,
    options: &Options,
) -> std::result::Result<(), CliError> {
    for code in &options.only {
        if !CODES.contains(&code.as_str()) {
            return Err(CliError::Usage(anyhow::anyhow!(
                "unknown --only check '{code}'; valid checks: {}",
                CODES.join(", ")
            )));
        }
    }
    let report = lint(root, options).await.map_err(CliError::Usage)?;
    match format {
        Format::Text => print_text(&report),
        Format::Json => {
            println!(
                "{}",
                crate::report::json_pretty(&report).map_err(CliError::Verify)?
            );
        }
    }
    if report.ok {
        return Ok(());
    }
    let budget = options
        .max_warnings
        .map_or_else(String::new, |budget| format!(", {budget} allowed"));
    Err(CliError::Verify(anyhow::anyhow!(
        "{} guide error(s), {} warning(s){budget}; see the diagnostics above",
        report.errors,
        report.warnings
    )))
}

/// Collects every finding for a workspace.
///
/// # Errors
///
/// Returns an error when `AGENTS.md` is absent (a lint over nothing would
/// report `ok` for a guide layer that does not exist) or the config cannot be
/// loaded.
pub async fn lint(root: &Path, options: &Options) -> Result<LintReport> {
    let agents = guides(root)?;
    if agents.is_empty() {
        anyhow::bail!(
            "no AGENTS.md found at {}; run `do-harness init` or point --root at the workspace",
            root.display()
        );
    }
    let cfg = config::load(root, None).await?;
    let mut diagnostics = Vec::new();
    for path in &agents {
        let text = std::fs::read_to_string(path)?;
        let relative = path.strip_prefix(root).unwrap_or(path);
        broken_skill_references(&text, root, relative, &mut diagnostics);
        duplicate_instructions(&text, relative, &mut diagnostics);
    }
    uncovered_skills(root, &cfg, &mut diagnostics);
    let measurements = budget::measure(root, &agents, &cfg.guides, &mut diagnostics);
    diagnostics.sort_by(|left, right| {
        (&left.path, left.line, left.code).cmp(&(&right.path, right.line, right.code))
    });
    if !options.only.is_empty() {
        diagnostics.retain(|item| options.only.iter().any(|code| code == item.code));
    }
    let errors = diagnostics.iter().filter(|item| item.is_error()).count();
    let infos = diagnostics.iter().filter(|item| item.is_info()).count();
    let warnings = diagnostics.len() - errors - infos;
    let max_warnings = if options.strict {
        Some(0)
    } else {
        options.max_warnings
    };
    Ok(LintReport {
        root: root.display().to_string(),
        warnings,
        infos,
        max_warnings,
        errors,
        ok: errors == 0 && max_warnings.is_none_or(|budget| warnings <= budget),
        diagnostics,
        guides: measurements,
        budget_bytes: cfg.guides.budget_bytes,
    })
}

/// Warns when two guide files repeat the same substantive instruction.
///
/// A repeated line is not always wrong (a short rule can bear restating), so
/// the check only reports lines with real content: at least 40 characters and
/// not a heading, fence, table, or bare path.
fn duplicate_instructions(text: &str, relative: &Path, diagnostics: &mut Vec<Diagnostic>) {
    let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (index, line) in text.lines().enumerate() {
        let instruction = line.trim();
        if instruction.len() < 40
            || instruction.starts_with(['#', '|', '>', '`', '-', '*'])
            || instruction.starts_with("<!--")
        {
            continue;
        }
        if let Some(first) = seen.get(instruction) {
            diagnostics.push(Diagnostic::warning(
                "duplicate-instruction",
                relative,
                index + 1,
                format!("repeats the instruction first seen on line {first}"),
            ));
        } else {
            seen.insert(instruction, index + 1);
        }
    }
}

/// Warns when a skill is neither named by a sensor nor declared by routing.
///
/// This is a heuristic, and deliberately a warning: a sensor may cover a skill
/// without naming it (a broad `cargo test` covers every guide claim), and a
/// skill may be intentionally advisory. The signal is "no sensor mentions this
/// skill at all", which is what a scaffolded guide drifting from the feedback
/// layer looks like.
///
/// A skill its routing table declares is `info` instead: nothing in the sensor
/// pack *can* name an instruction an agent follows, and the routing file is
/// where that skill is actually exercised, so warning about it was
/// unactionable noise that made the whole lint ungatable (#857).
fn uncovered_skills(root: &Path, cfg: &config::Config, diagnostics: &mut Vec<Diagnostic>) {
    let routes = routing_table(root);
    let skills = root.join(".agents/skills");
    let Ok(entries) = std::fs::read_dir(&skills) else {
        return;
    };
    let mut haystack = String::new();
    let mut watchers: Vec<globset::GlobMatcher> = Vec::new();
    for sensor in cfg.effective_sensors() {
        haystack.push_str(&sensor.name);
        haystack.push('\n');
        haystack.push_str(&sensor.argv.join(" "));
        haystack.push('\n');
        haystack.push_str(&sensor.when_changed.join(" "));
        haystack.push('\n');
        for pattern in &sensor.when_changed {
            let Ok(glob) = globset::GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
            else {
                continue;
            };
            watchers.push(glob.compile_matcher());
        }
    }
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(ToOwned::to_owned) else {
            continue;
        };
        let contract = entry.path().join("SKILL.md");
        if !contract.is_file() {
            diagnostics.push(Diagnostic::error(
                "skill-without-contract",
                Path::new(".agents/skills").join(&name).as_path(),
                0,
                "skill directory has no SKILL.md".to_owned(),
            ));
            continue;
        }
        // A sensor that watches the whole tree reads every skill without
        // naming one, so a matching `when-changed` glob is coverage too: only a
        // text haystack made `.agents/skills/**` count for nothing (#790).
        let directory = Path::new(SKILLS_ROOT).join(&name);
        let contract = directory.join("SKILL.md");
        let watched = watchers
            .iter()
            .any(|matcher| matcher.is_match(&directory) || matcher.is_match(&contract));
        if watched || haystack.contains(&name) {
            continue;
        }
        if routes
            .as_ref()
            .is_some_and(|table| declares_skill(table, &name))
        {
            diagnostics.push(Diagnostic::info(
                "skill-routed-only",
                contract.as_path(),
                0,
                format!("no sensor names this skill; {ROUTING_FILE} routes it"),
            ));
            continue;
        }
        diagnostics.push(Diagnostic::warning(
            "skill-without-sensor",
            contract.as_path(),
            0,
            "no configured sensor names this skill or its directory".to_owned(),
        ));
    }
}

/// The routing table a repository declares, if it has one.
///
/// The file's schema belongs to the adopter, so only the skill names it
/// mentions are read out of it: a declared name means the skill is routed
/// somewhere, whatever the table's own shape.
const ROUTING_FILE: &str = ".agents/skills/skill-rules.json";

/// The routing table's contents, when the workspace has one.
fn routing_table(root: &Path) -> Option<String> {
    std::fs::read_to_string(root.join(ROUTING_FILE)).ok()
}

/// Whether the routing table names `skill` as a JSON string.
fn declares_skill(table: &str, skill: &str) -> bool {
    table.contains(&format!("\"{skill}\""))
}

fn print_text(report: &LintReport) {
    for diagnostic in &report.diagnostics {
        let location = if diagnostic.line == 0 {
            diagnostic.path.clone()
        } else {
            format!("{}:{}", diagnostic.path, diagnostic.line)
        };
        println!(
            "{} [{}] {}: {}",
            diagnostic.severity.to_uppercase(),
            diagnostic.code,
            location,
            diagnostic.message
        );
    }
    for guide in &report.guides {
        let budget = report
            .budget_bytes
            .map_or_else(String::new, |budget| format!(" of {budget}"));
        println!(
            "GUIDE {} {} bytes, loads {}{budget}",
            guide.path, guide.bytes, guide.loaded_bytes
        );
    }
    let budget = report
        .max_warnings
        .map_or_else(String::new, |budget| format!(", {budget} allowed"));
    println!(
        "{} error(s), {} warning(s){budget}, {} info(s)",
        report.errors, report.warnings, report.infos
    );
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::guides::skill_references;
    use super::*;

    #[test]
    fn skill_references_find_both_spellings() {
        let refs = skill_references("see skill://harness and `.agents/skills/pr-triage/SKILL.md`.");
        assert_eq!(
            refs,
            vec![
                ".agents/skills/harness/SKILL.md".to_owned(),
                ".agents/skills/pr-triage/SKILL.md".to_owned(),
            ]
        );
    }

    #[test]
    fn duplicate_lines_become_warnings_and_short_ones_do_not() {
        let text = "This sentence is long enough to count as an instruction.\nThis sentence is long enough to count as an instruction.\nshort\n";
        let mut diagnostics = Vec::new();
        duplicate_instructions(text, Path::new("AGENTS.md"), &mut diagnostics);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "duplicate-instruction");
        assert_eq!(diagnostics[0].line, 2);
    }

    #[test]
    fn headings_and_tables_are_not_instructions() {
        let text = "# This heading is long enough to be mistaken for an instruction\n| a | b |\n";
        let mut diagnostics = Vec::new();
        duplicate_instructions(text, Path::new("AGENTS.md"), &mut diagnostics);
        assert_eq!(diagnostics.len(), 0);
    }
}
