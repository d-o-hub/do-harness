//! `skills docs --commands`: validate documented `do-harness` invocations
//! against the compiled Clap tree (#879).
//!
//! The existing `skills docs` gate checks catalog entries, paths, and plan
//! references. A skill can still point agents at an obsolete subcommand or a
//! valid flag on the wrong command. This module catches that drift offline by
//! reusing the [`CliContract`] that `docs sync` renders from `Cli::command()`
//! and validating every literal `do-harness` invocation found in skill
//! markdown.
//!
//! Three categories of snippet are handled explicitly:
//!
//! - **Literal invocations** are validated token by token: subcommand names
//!   (including visible aliases), global arguments, nested commands, flags,
//!   and flag ownership. Placeholders (`<id>`, `<name>`, `N`) satisfy value
//!   positions without being checked as literals.
//! - **Illustrative snippets** (using shell syntax like `[OPTIONS]`,
//!   `<SUBCOMMAND>`, pipes, redirects, `&&`, `||`, `;`) are skipped and
//!   tracked so missing coverage is visible.
//! - **Dynamic shell** (command substitution `$(...)`, backtick substitution,
//!   variable references `$VAR`) is never executed and never validated; it is
//!   tracked as skipped.
//!
//! Reverse completeness (every Clap command must appear in the docs) is
//! limited to explicitly designated CLI reference material — `docs/cli.md` —
//! so task-focused skills stay concise and may reference unrelated tools.

pub(crate) mod extract;
mod validate;

use std::fmt;
use std::path::Path;

use crate::docs_generation::{CliContract, build as build_contract};

use super::catalog;
use extract::{extract_invocations, tokenize};
use validate::{ValidationIndex, build_index, replace_last_segment, validate_invocation};

/// A rejected `do-harness` invocation in documentation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CommandFinding {
    /// Repository-relative path of the file containing the invocation.
    pub file: String,
    /// 1-based line number of the invocation.
    pub line: usize,
    /// The offending token.
    pub token: String,
    /// Why the token was rejected.
    pub reason: String,
}

impl fmt::Display for CommandFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: '{}' {}",
            self.file, self.line, self.token, self.reason
        )
    }
}

/// A snippet that was skipped rather than validated.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SkippedSnippet {
    /// Repository-relative path of the file containing the snippet.
    pub file: String,
    /// 1-based line number of the snippet.
    pub line: usize,
    /// Why the snippet was skipped.
    pub reason: String,
}

/// The result of a command-validation pass.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CommandReport {
    /// The rejected invocations, in document order.
    pub findings: Vec<CommandFinding>,
    /// Snippets that were skipped rather than validated.
    pub skipped: Vec<SkippedSnippet>,
    /// How many literal invocations were validated.
    pub checked: usize,
}

/// A `skills docs --commands` run that must map to a specific exit code.
#[derive(Debug)]
pub enum CommandError {
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CommandError {}

/// Validates all `do-harness` invocations found in the skill tree and in
/// designated CLI reference material.
///
/// # Errors
///
/// [`CommandError::Usage`] when the skill tree cannot be read.
pub fn check_commands(
    root: &Path,
    include_cli_reference: bool,
) -> Result<CommandReport, CommandError> {
    let contract = build_contract();
    let index = build_index(&contract);
    let mut findings = Vec::new();
    let mut skipped = Vec::new();
    let mut checked = 0;

    let catalog = catalog::scan_read_only(root)
        .map_err(|error| CommandError::Usage(format!("cannot read the skill tree: {error}")))?;

    for skill in &catalog.skills {
        scan_markdown_file(
            root,
            &skill.path,
            &index,
            &mut findings,
            &mut skipped,
            &mut checked,
        );

        let skill_dir = root
            .join(&skill.path)
            .parent()
            .map_or_else(|| root.join(&skill.path), Path::to_path_buf);
        scan_skill_references(
            root,
            &skill_dir,
            &index,
            &mut findings,
            &mut skipped,
            &mut checked,
        );
    }

    if include_cli_reference {
        let cli_doc = root.join("docs/cli.md");
        if cli_doc.is_file() {
            let relative = "docs/cli.md".to_string();
            scan_markdown_file(
                root,
                &relative,
                &index,
                &mut findings,
                &mut skipped,
                &mut checked,
            );
            check_reverse_completeness(root, &relative, &contract, &mut findings);
        }
    }

    Ok(CommandReport {
        findings,
        skipped,
        checked,
    })
}

/// Scans one markdown file for `do-harness` invocations.
fn scan_markdown_file(
    root: &Path,
    relative: &str,
    index: &ValidationIndex,
    findings: &mut Vec<CommandFinding>,
    skipped: &mut Vec<SkippedSnippet>,
    checked: &mut usize,
) {
    let path = root.join(relative);
    let Ok(body) = std::fs::read_to_string(&path) else {
        return;
    };
    let (invocations, file_skipped) = extract_invocations(relative, &body);
    skipped.extend(file_skipped);
    for (line, invocation) in invocations {
        let tokens = tokenize(&invocation);
        let mut file_findings = validate_invocation(relative, line, &tokens, index);
        if file_findings.is_empty() {
            *checked += 1;
        }
        findings.append(&mut file_findings);
    }
}

/// Scans reference markdown files within a skill directory.
fn scan_skill_references(
    root: &Path,
    skill_dir: &Path,
    index: &ValidationIndex,
    findings: &mut Vec<CommandFinding>,
    skipped: &mut Vec<SkippedSnippet>,
    checked: &mut usize,
) {
    for subdir in ["references", "scripts", "assets"] {
        let dir = skill_dir.join(subdir);
        if !dir.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("md") {
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let relative_str = relative.to_string_lossy().replace('\\', "/");
            scan_markdown_file(root, &relative_str, index, findings, skipped, checked);
        }
    }
}

/// Checks that every visible Clap command path appears in the designated CLI
/// reference document (reverse completeness).
fn check_reverse_completeness(
    root: &Path,
    relative: &str,
    contract: &CliContract,
    findings: &mut Vec<CommandFinding>,
) {
    let path = root.join(relative);
    let Ok(body) = std::fs::read_to_string(&path) else {
        return;
    };

    for cmd in &contract.commands {
        if cmd.path.is_empty() {
            continue;
        }
        let heading = format!("### `{}`", cmd.path);
        let heading4 = format!("#### `{}`", cmd.path);
        let backtick_mention = format!("`do-harness {}", cmd.path);

        let documented =
            body.contains(&heading) || body.contains(&heading4) || body.contains(&backtick_mention);

        let alias_documented = cmd.aliases.iter().any(|alias| {
            let alias_path = replace_last_segment(&cmd.path, alias);
            body.contains(&format!("### `{alias_path}`"))
                || body.contains(&format!("#### `{alias_path}`"))
                || body.contains(&format!("`do-harness {alias_path}"))
        });

        if !documented && !alias_documented {
            findings.push(CommandFinding {
                file: relative.to_string(),
                line: 0,
                token: cmd.path.clone(),
                reason: "command is not documented in the CLI reference".to_string(),
            });
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
