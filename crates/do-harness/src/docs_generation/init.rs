//! `do-harness docs init`: the adoption path for the documentation contract.
//!
//! `docs sync --write` rewrites the regions that exist and refuses to insert a
//! missing one, which left an adopting repository with no way in: the CLI
//! reference needs one marker pair per visible command path (113 of them at
//! 0.11.0), the README needs its `cli-commands` pair, `tests/fixtures/
//! cli-contract.json` had to be copied out of another checkout, and
//! `docs/contracts.toml` had no template at all (#854). Every one of those
//! artifacts is rendered from `Cli::command()`, so the bootstrap renders them.
//!
//! Nothing here overwrites prose: a file that already exists is left exactly as
//! it is and reported, and the run ends with the ordinary sync verdict so an
//! existing document with a missing region is named rather than mangled.

use std::fmt;
use std::fmt::Write as _;
use std::path::Path;

use super::contract::CliContract;
use super::render;
use super::sync::{
    CLI_REFERENCE_FILE, COMMAND_REGION_PREFIX, CONTRACT_FILE, GLOBALS_REGION, README_FILE,
    README_REGION, Report, check_contract,
};

/// The starter policy `docs links` and `docs pins` read.
pub const CONTRACTS_FILE: &str = "docs/contracts.toml";

/// A bootstrap run that must map to a specific process exit code.
#[derive(Debug)]
pub enum InitError {
    /// The artifacts exist but the documentation is still out of sync: exit 1.
    Violation(String),
    /// Usage or environment error: exit 2.
    Usage(String),
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(message) | Self::Usage(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for InitError {}

/// What one bootstrap run did, and what it left alone.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Created {
    /// Artifacts this run created.
    pub written: Vec<String>,
    /// Artifacts that already existed and were therefore not touched.
    pub kept: Vec<String>,
}

/// Runs `do-harness docs init` against this binary's own CLI definitions.
///
/// # Errors
///
/// As [`bootstrap`], plus [`InitError::Violation`] when the artifacts are in
/// place but the documentation is still out of sync — an existing document
/// whose marker pairs must be added by hand.
pub fn run(root: &Path) -> Result<(), InitError> {
    let contract = super::contract::build();
    let (created, report) = bootstrap(root, &contract, super::sync::ci_is_set())?;
    println!("{}", summary(&created, &report));
    if report.is_clean() {
        Ok(())
    } else {
        Err(InitError::Violation(String::from(
            "docs init: the documentation is still out of sync; see the report above",
        )))
    }
}

/// Renders every documentation artifact an adopting repository does not have.
///
/// # Errors
///
/// Returns [`InitError::Usage`] when writing is refused (a `CI` run) or the
/// contract records no command paths.
pub fn bootstrap(
    root: &Path,
    contract: &CliContract,
    ci_is_set: bool,
) -> Result<(Created, Report), InitError> {
    if ci_is_set {
        return Err(InitError::Usage(String::from(
            "docs init: refusing to write documentation while CI is set; bootstrap once locally and commit the result",
        )));
    }
    if contract.commands.is_empty() {
        return Err(InitError::Usage(String::from(
            "docs init: the contract recorded no command paths — refusing to write a reference that documents nothing",
        )));
    }
    let mut created = Created::default();
    create_reference(root, contract, &mut created)?;
    create_readme(root, contract, &mut created)?;
    create_file(
        root,
        CONTRACT_FILE,
        &render::contract_json(contract),
        &mut created,
    )?;
    create_file(root, CONTRACTS_FILE, &contracts_policy(root), &mut created)?;
    Ok((created, check_contract(root, contract)))
}

/// The one-line summary of a bootstrap run.
#[must_use]
pub fn summary(created: &Created, report: &Report) -> String {
    let mut out = String::new();
    if created.written.is_empty() {
        out.push_str("docs init: every documentation artifact was already present\n");
    } else {
        out.push_str("docs init: created\n");
        for path in &created.written {
            out.push_str("  ");
            out.push_str(path);
            out.push('\n');
        }
    }
    for path in &created.kept {
        let _ = writeln!(out, "  kept {path} (already present)");
    }
    if report.is_clean() {
        let _ = writeln!(
            out,
            "generated documentation is in sync: {} verified",
            report.checked
        );
    } else {
        out.push_str(&report.message());
    }
    out
}

/// Creates `docs/cli.md` with a marker pair for every generated block.
fn create_reference(
    root: &Path,
    contract: &CliContract,
    created: &mut Created,
) -> Result<(), InitError> {
    create_file(
        root,
        CLI_REFERENCE_FILE,
        &reference_skeleton(contract),
        created,
    )
}

/// Creates the README, or appends its region when the file has none.
fn create_readme(
    root: &Path,
    contract: &CliContract,
    created: &mut Created,
) -> Result<(), InitError> {
    let path = root.join(README_FILE);
    let block = region(README_REGION, &render::readme_block(contract));
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return create_file(
                root,
                README_FILE,
                &format!(
                    "# {}\n\n## Command reference\n\n{block}",
                    repository_name(root)
                ),
                created,
            );
        }
        Err(err) => {
            return Err(InitError::Usage(format!("{README_FILE}: {err}")));
        }
    };
    if text.contains(&format!("<!-- BEGIN GENERATED: {README_REGION} -->")) {
        created.kept.push(String::from(README_FILE));
        return Ok(());
    }
    let mut updated = text;
    if !updated.ends_with('\n') {
        updated.push('\n');
    }
    let _ = writeln!(updated, "\n## Command reference\n\n{block}");
    write(root, README_FILE, &updated)?;
    created
        .written
        .push(format!("{README_FILE} (region `{README_REGION}`)"));
    Ok(())
}

/// Writes `relative` when it does not exist yet, recording the outcome.
fn create_file(
    root: &Path,
    relative: &str,
    content: &str,
    created: &mut Created,
) -> Result<(), InitError> {
    let path = root.join(relative);
    if path.exists() {
        created.kept.push(relative.to_owned());
        return Ok(());
    }
    write(root, relative, content)?;
    created.written.push(relative.to_owned());
    Ok(())
}

/// Writes one artifact, creating its parent directory.
fn write(root: &Path, relative: &str, content: &str) -> Result<(), InitError> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| InitError::Usage(format!("{}: {err}", parent.display())))?;
    }
    std::fs::write(&path, content)
        .map_err(|err| InitError::Usage(format!("{}: {err}", path.display())))
}

/// The reference document an adopter starts from: one section per block.
fn reference_skeleton(contract: &CliContract) -> String {
    let mut out = format!(
        "# CLI reference\n\nEvery block below is rendered from the CLI definitions, so it is\nregenerated rather than edited; repair drift with `{repair}`.\n\n## Global options\n\n{globals}",
        repair = super::sync::REPAIR_COMMAND,
        globals = region(GLOBALS_REGION, &render::globals_block(contract)),
    );
    for command in &contract.commands {
        let _ = write!(
            out,
            "\n## `{}`\n\n{}",
            command.path,
            region(
                &format!("{COMMAND_REGION_PREFIX}{}", command.path),
                &render::command_block(command)
            )
        );
    }
    out
}

/// Renders one marker pair; the content must end at a line boundary.
fn region(id: &str, content: &str) -> String {
    let mut rendered = String::with_capacity(content.len() + 96);
    let _ = writeln!(rendered, "<!-- BEGIN GENERATED: {id} -->");
    rendered.push_str(content);
    if !content.ends_with('\n') {
        rendered.push('\n');
    }
    let _ = writeln!(rendered, "<!-- END GENERATED: {id} -->");
    rendered
}

/// The repository's directory name, used as the README title of a new file.
fn repository_name(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Repository")
        .to_owned()
}

/// A starter `docs/contracts.toml`, one rule per directory that holds tracked
/// Markdown, classified by convention and documented as a starting point.
#[must_use]
pub fn contracts_policy(root: &Path) -> String {
    let mut out = String::from(
        "version = 1\n\n# Starter policy written by `do-harness docs init`: one rule per directory\n# that holds tracked Markdown. Review each classification and reason before\n# relying on it; `maintained` documents are the ones the link gate verifies.\n",
    );
    let mut files = tracked_markdown(root);
    if files.is_empty() {
        out.push_str(
            "# No tracked Markdown was found, so this policy declares none. Add a\n# `[[rules]]` entry per maintained document.\n",
        );
        return out;
    }
    files.sort();
    for (pattern, classification) in rules(&files) {
        let _ = writeln!(
            out,
            "\n[[rules]]\n{pattern}\nclassification = \"{classification}\"\nreason = \"{}\"",
            reason(classification)
        );
    }
    out
}

/// One `path`/`glob` line and the classification for it.
fn rules(files: &[String]) -> Vec<(String, &'static str)> {
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for file in files {
        let key = match file.rsplit_once('/') {
            Some((dir, _)) => format!("glob = \"{dir}/*.md\""),
            None => format!("path = \"{file}\""),
        };
        if out.iter().any(|(existing, _)| existing == &key) {
            continue;
        }
        out.push((key, classify(file)));
    }
    out
}

/// The conventional classification for a tracked Markdown path.
fn classify(file: &str) -> &'static str {
    if file.starts_with("vendor/") || file.contains("/vendor/") {
        "vendored"
    } else if file.starts_with("docs/releases/") {
        "historical"
    } else if file.starts_with("tests/") || file.contains("/tests/") {
        "fixture"
    } else {
        "maintained"
    }
}

/// Why a rule carries its classification, so the policy is self-explaining.
fn reason(classification: &str) -> &'static str {
    match classification {
        "vendored" => {
            "Vendored third-party documentation; its links belong to the upstream project."
        }
        "historical" => "Historical release notes; their links describe the release they record.",
        "fixture" => {
            "Test fixture documentation, referenced by path rather than maintained as prose."
        }
        _ => "Maintained documentation whose local links and anchors must resolve.",
    }
}

/// Tracked Markdown paths, from the git index the repository already has.
fn tracked_markdown(root: &Path) -> Vec<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--", "*.md"])
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect()
}
