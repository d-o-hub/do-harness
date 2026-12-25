//! `skills docs`: the drift gate between the skill tree and its documentation.
//!
//! Port of `scripts/check-skills-docs.sh` (#799, part of #684). `docs/skills.md`
//! is how an adopter finds a skill at all, so the guide and the tree it
//! describes must agree in both directions, and every repository path the guide
//! names must still exist. Three claims are checked, all re-derivable from the
//! tree:
//!
//! 1. `docs/skills.md` documents exactly the skills under `.agents/skills/`,
//!    with no skill missing and no row naming a skill that is gone;
//! 2. every repository-relative path the guide and the `README.md` `## Skills`
//!    section name exists;
//! 3. an epic plan cites a lessons file by *path*, never by an ordinal, and the
//!    file it names exists under `.agents/skills/`;
//! 4. every relative Markdown link in a `.agents/skills/*/SKILL.md` entry point
//!    resolves inside the checkout (#945), which the maintained-document gate
//!    cannot see because it classifies the tree as fixture.
//!
//! The canonical name list comes from [`catalog::scan_read_only`], the same walk
//! `skills suggest` and `skills drift` use, so the two gates cannot disagree
//! about what a skill is. Only frontmatter is read, never a body.
//!
//! `--fix` rebuilds the catalog table from those names and preserves the
//! purpose cell of every row it keeps; purposes are judgement, names are
//! mechanical. A new row carries an empty purpose for the author to fill.
//!
//! Exit codes follow the CLI contract: 0 when the guide and the tree agree, 1
//! for findings, 2 on usage (an unreadable guide or an empty skill tree, which
//! would make the drift comparison vacuous).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::Serialize;

use super::catalog;
use super::docs_commands;
use super::docs_fix;
use super::entry_links;
use crate::report::Format;

/// The skill catalog guide, relative to the workspace root.
pub const SKILLS_DOC: &str = "docs/skills.md";

/// The root README, whose `## Skills` section must point at the guide.
pub const README: &str = "README.md";

/// Directory scalar-relative names of epic plans, relative to the root.
const EPIC_DIR: &str = "plans";

/// Suffix that marks an epic plan.
const EPIC_SUFFIX: &str = "-epic.md";

/// The heading whose section must cite the guide.
const README_SECTION: &str = "## Skills";

/// Prefixes of a backticked path that counts as a claim about the tree.
const PATH_PREFIXES: [&str; 6] = [
    ".agents",
    "scripts",
    "docs",
    "crates",
    "plans",
    "integrations",
];

/// The suffix of a skill-relative lessons file an epic may cite.
const HEURISTICS_REFERENCE: &str = "/references/heuristics.md";

/// One rejected claim about the skill documentation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The message `FAIL: ` prefixes.
    pub message: String,
}

/// The result of one `skills docs` run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// How many canonical skills the tree holds.
    pub skills: usize,
    /// How many of their `SKILL.md` entry points the link rule read.
    pub entry_points: usize,
    /// The rejected claims, in check order.
    pub findings: Vec<Finding>,
    /// `findings.len()`, carried so a JSON reader needs no second pass.
    pub findings_count: usize,
    /// Whether this run rewrote the catalog table.
    pub fixed: bool,
    /// Command-validation result, when `--commands` was passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commands: Option<docs_commands::CommandReport>,
}

/// The result of a `skills docs --fix` run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Fixed {
    /// Whether the catalog table changed.
    pub changed: bool,
}

/// A `skills docs` run that must map to a specific exit code.
#[derive(Debug)]
pub enum DocsError {
    /// A finding against the documentation: exit 1.
    Violation(String),
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for DocsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(message) | Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for DocsError {}

/// Runs the gate, or rewrites the catalog table when `fix` is set.
///
/// # Errors
///
/// [`DocsError::Violation`] when the guide drifts from the tree, and
/// [`DocsError::Usage`] when the guide or the skill tree cannot be trusted.
pub fn run(root: &Path, fix: bool, commands: bool, format: Format) -> Result<(), DocsError> {
    if fix {
        let changed = docs_fix::fix_table(root)?;
        return match format {
            Format::Json => {
                let body = crate::report::json_pretty(&Fixed { changed })
                    .map_err(|error| DocsError::Usage(error.to_string()))?;
                println!("{body}");
                Ok(())
            }
            Format::Text => {
                if changed {
                    println!("skills docs --fix: rewrote the catalog table in {SKILLS_DOC}");
                } else {
                    println!("skills docs --fix: no changes");
                }
                Ok(())
            }
        };
    }
    let report = check(root, commands)?;
    match format {
        Format::Json => {
            let body = crate::report::json_pretty(&report)
                .map_err(|error| DocsError::Usage(error.to_string()))?;
            println!("{body}");
        }
        Format::Text => {
            for finding in &report.findings {
                println!("FAIL: {}", finding.message);
            }
            if let Some(cmd_report) = &report.commands {
                for finding in &cmd_report.findings {
                    println!("FAIL: {finding}");
                }
                if !cmd_report.skipped.is_empty() {
                    eprintln!(
                        "skills docs: {} snippet(s) skipped (dynamic or illustrative)",
                        cmd_report.skipped.len()
                    );
                }
            }
            if report.findings.is_empty()
                && report
                    .commands
                    .as_ref()
                    .is_none_or(|c| c.findings.is_empty())
            {
                let cmd_detail = report.commands.as_ref().map_or_else(String::new, |c| {
                    format!(", {} command invocation(s) validated", c.checked)
                });
                println!(
                    "skills docs OK: {SKILLS_DOC} matches {} skill(s), all documented paths exist, {} entry point(s) link-clean{cmd_detail}",
                    report.skills, report.entry_points
                );
            }
        }
    }
    let has_findings = !report.findings.is_empty()
        || report
            .commands
            .as_ref()
            .is_some_and(|c| !c.findings.is_empty());
    if has_findings {
        let count =
            report.findings_count + report.commands.as_ref().map_or(0, |c| c.findings.len());
        Err(DocsError::Violation(format!(
            "{count} skill documentation finding(s)"
        )))
    } else {
        Ok(())
    }
}

/// Reads the tree and the guide and evaluates every rule.
///
/// # Errors
///
/// [`DocsError::Usage`] when the guide, the README, or the skill tree cannot be
/// read, and [`DocsError::Violation`] when the tree holds no skill at all.
pub fn check(root: &Path, commands: bool) -> Result<Report, DocsError> {
    let skills = canonical_skills(root)?;
    let names: Vec<String> = skills.iter().map(|skill| skill.name.clone()).collect();
    let guide = std::fs::read_to_string(root.join(SKILLS_DOC))
        .map_err(|error| DocsError::Usage(format!("cannot read {SKILLS_DOC}: {error}")))?;
    let readme = std::fs::read_to_string(root.join(README))
        .map_err(|error| DocsError::Usage(format!("cannot read {README}: {error}")))?;

    let mut findings = Vec::new();
    documented_skills(&names, &guide, &mut findings);
    documented_paths(&guide, &readme, root, &mut findings);
    readme_pointer(&readme, &mut findings);
    epic_citations(root, &mut findings);
    let entry_points: Vec<String> = skills.iter().map(|skill| skill.path.clone()).collect();
    findings.extend(
        entry_links::check(root, &entry_points)
            .into_iter()
            .map(|message| Finding { message }),
    );

    let command_report = if commands {
        Some(
            docs_commands::check_commands(root, true).map_err(|error| match error {
                docs_commands::CommandError::Usage(message) => DocsError::Usage(message),
            })?,
        )
    } else {
        None
    };

    Ok(Report {
        skills: names.len(),
        entry_points: skills.len(),
        findings_count: findings.len(),
        findings,
        fixed: false,
        commands: command_report,
    })
}

/// The canonical skills, or a usage error when the tree is empty.
///
/// Names and entry-point paths come from one walk, so the drift rules and the
/// link rule cannot disagree about what the tree holds.
pub(super) fn canonical_skills(root: &Path) -> Result<Vec<catalog::SkillMetadata>, DocsError> {
    let catalog = catalog::scan_read_only(root)
        .map_err(|error| DocsError::Usage(format!("cannot read the skill tree: {error}")))?;
    if catalog.skills.is_empty() {
        return Err(DocsError::Violation(format!(
            "no skills found under {}/ (empty catalog)",
            catalog::SKILL_ROOT.trim_end_matches('/')
        )));
    }
    Ok(catalog.skills)
}

/// Rules 1: the guide documents exactly the skills the tree holds.
fn documented_skills(names: &[String], guide: &str, findings: &mut Vec<Finding>) {
    let documented = documented_names(guide);
    for name in names {
        if !documented.contains_key(name.as_str()) {
            findings.push(Finding {
                message: format!("{SKILLS_DOC} is missing skill '{name}' (run with --fix)"),
            });
        }
    }
    for name in documented.keys() {
        if !names.iter().any(|known| known == name) {
            let line = documented.get(name).copied().unwrap_or_default();
            findings.push(Finding {
                message: format!("{SKILLS_DOC}:{line} names stale skill '{name}' (run with --fix)"),
            });
        }
    }
}

/// The documented skill rows: name to 1-based line number.
fn documented_names(guide: &str) -> BTreeMap<String, usize> {
    let mut documented = BTreeMap::new();
    for (index, line) in guide.lines().enumerate() {
        let Some(rest) = line.strip_prefix("| `") else {
            continue;
        };
        let Some(end) = rest.find('`') else {
            continue;
        };
        documented
            .entry(rest[..end].to_owned())
            .or_insert(index + 1);
    }
    documented
}

/// Rule 2: every repository path the guide and the README section name exists.
fn documented_paths(guide: &str, readme: &str, root: &Path, findings: &mut Vec<Finding>) {
    let mut claimed: Vec<String> = backticked_paths(guide);
    claimed.extend(backticked_paths(&readme_section(readme)));
    claimed.sort();
    claimed.dedup();
    for path in claimed {
        if !root.join(&path).exists() {
            findings.push(Finding {
                message: format!("documented path '{path}' does not exist"),
            });
        }
    }
}

/// Rule 3: the README `## Skills` section points at the guide.
fn readme_pointer(readme: &str, findings: &mut Vec<Finding>) {
    if !readme_section(readme).contains(SKILLS_DOC) {
        findings.push(Finding {
            message: format!("{README} {README_SECTION} section does not point at {SKILLS_DOC}"),
        });
    }
}

/// Rule 4: an epic cites a lessons file by path, and the file exists.
fn epic_citations(root: &Path, findings: &mut Vec<Finding>) {
    let Ok(entries) = std::fs::read_dir(root.join(EPIC_DIR)) else {
        return;
    };
    let mut epics: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(EPIC_SUFFIX))
        })
        .collect();
    epics.sort();

    for epic in epics {
        let relative = format!(
            "{EPIC_DIR}/{}",
            epic.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
        );
        let Ok(body) = std::fs::read_to_string(&epic) else {
            continue;
        };
        for (index, line) in body.lines().enumerate() {
            if cites_numbered_heuristic(line) {
                findings.push(Finding {
                    message: format!(
                        "{relative}:{} cites a numbered heuristic; cite the file instead",
                        index + 1
                    ),
                });
            }
        }
        let mut cited: Vec<String> = heuristic_references(&body);
        cited.sort();
        cited.dedup();
        for reference in cited {
            let cited_path = format!(
                "{}/{}",
                catalog::SKILL_ROOT.trim_end_matches('/'),
                reference
            );
            if !root.join(&cited_path).exists() {
                findings.push(Finding {
                    message: format!("{relative} cites {reference}, which does not exist"),
                });
            }
        }
    }
}

/// Whether a line cites a lessons entry by ordinal (`heuristic 18`).
fn cites_numbered_heuristic(line: &str) -> bool {
    let needle = "heuristic ";
    let mut rest = line;
    while let Some(at) = rest.find(needle) {
        let after = &rest[at + needle.len()..];
        if after.starts_with(|character: char| character.is_ascii_digit()) {
            return true;
        }
        rest = after;
    }
    false
}

/// The `<skill>/references/heuristics.md` citations in a document.
fn heuristic_references(body: &str) -> Vec<String> {
    let mut references = Vec::new();
    let mut cursor = 0;
    while let Some(at) = body[cursor..].find(HEURISTICS_REFERENCE) {
        let end = cursor + at;
        let mut start = end;
        while start > 0 && is_skill_char(body.as_bytes()[start - 1]) {
            start -= 1;
        }
        if start < end {
            references.push(body[start..end + HEURISTICS_REFERENCE.len()].to_owned());
        }
        cursor = end + HEURISTICS_REFERENCE.len();
    }
    references
}

/// Whether `byte` belongs to a skill directory name.
fn is_skill_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

/// The lines of the README `## Skills` section.
fn readme_section(readme: &str) -> String {
    let mut section = String::new();
    let mut inside = false;
    for line in readme.lines() {
        if line.trim_end() == README_SECTION {
            inside = true;
            continue;
        }
        if inside && line.starts_with("## ") {
            break;
        }
        if inside {
            section.push_str(line);
            section.push('\n');
        }
    }
    section
}

/// Every backticked repository path a document claims exists.
fn backticked_paths(text: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut rest = text;
    while let Some(tick) = rest.find('`') {
        let after = &rest[tick + 1..];
        let Some(prefix) = PATH_PREFIXES.iter().find(|prefix| {
            after
                .strip_prefix(**prefix)
                .is_some_and(|tail| tail.starts_with('/'))
        }) else {
            rest = after;
            continue;
        };
        let claimed: String = after
            .chars()
            .take_while(|character| is_path_char(*character))
            .collect();
        if claimed.len() > prefix.len() {
            paths.push(claimed);
        }
        rest = after;
    }
    paths
}

/// Whether `character` belongs to the path alphabet the guide may claim.
fn is_path_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '/' | '*' | '-')
}

#[cfg(test)]
#[path = "docs_tests.rs"]
mod docs_tests;
