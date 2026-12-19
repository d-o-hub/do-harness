//! `release scaffold`: render the release workflow this repository's own facts
//! call for (#916).
//!
//! Adopting the release automation used to mean copying ~3000 lines of workflow
//! and adapting them by hand, which is where a stale version source or a publish
//! destination that does not exist in the adopter's repository enters the tree.
//! This command inverts it: it detects the adopter's release facts, renders a
//! workflow that carries *those* facts, and refuses when a fact it must render is
//! absent — so the generated file is a starting point an adopter can read, not a
//! copy of this project's release contract.
//!
//! Nothing here calls the network or writes outside the destination file, and
//! `--self-test` proves the detection and the renderer in scratch repositories.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::output;
use crate::report::Format;

mod profile;
mod render;
mod self_test;
#[cfg(test)]
#[path = "scaffold/tests.rs"]
mod tests;

/// Where a scaffolded release workflow lands by default.
const DEFAULT_OUT: &str = ".github/workflows/release.yml";

/// Whether one invocation changed the destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Written {
    /// The destination was created or replaced.
    Wrote,
    /// The destination already held these bytes.
    Unchanged,
}

/// How one `release scaffold` invocation behaves.
pub(super) struct Options {
    /// Write the workflow instead of printing it.
    pub(super) write: bool,
    /// Replace an existing destination the profile did not render.
    pub(super) force: bool,
    /// Output format.
    pub(super) format: Format,
    /// Destination override.
    pub(super) out: Option<PathBuf>,
    /// The crate to publish when the repository has several publishable ones.
    pub(super) crate_name: Option<String>,
    /// Run the hermetic can-fail proofs instead of rendering.
    pub(super) self_test: bool,
}

/// Runs one `release scaffold` invocation.
///
/// # Errors
///
/// Returns the detection refusal, the render refusal, or the write failure; the
/// caller classifies it (exit 1) rather than the command deciding its own exit
/// code.
pub(super) fn run(root: &Path, options: &Options) -> Result<()> {
    if options.self_test {
        return self_test::run().map(|_passed| ());
    }
    let profile = profile::detect(root, options.crate_name.as_deref())?;
    let workflow = render::render(&profile)?;
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| PathBuf::from(DEFAULT_OUT));
    let written =
        options.write && write_workflow(root, &out, &workflow, options.force)? == Written::Wrote;
    report(&profile, &out, &workflow, options, written)?;
    Ok(())
}

/// Writes the rendered workflow, refusing to replace a file it did not produce.
///
/// # Errors
///
/// Returns an error when the destination exists with different content and
/// `force` is not set, and when the directory or the file cannot be written.
pub(super) fn write_workflow(
    root: &Path,
    out: &Path,
    workflow: &str,
    force: bool,
) -> Result<Written> {
    let path = root.join(out);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    if path.is_file() {
        let existing = std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        if existing == workflow {
            return Ok(Written::Unchanged);
        }
        ensure!(
            force,
            "refusing to overwrite {}: it differs from what this profile renders. \
             Read it and pass --force to replace it.",
            path.display()
        );
    }
    std::fs::write(&path, workflow)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(Written::Wrote)
}

/// Reports the profile and where the workflow went.
fn report(
    profile: &profile::Profile,
    out: &Path,
    workflow: &str,
    options: &Options,
    written: bool,
) -> Result<()> {
    match options.format {
        Format::Text => {
            output::out(format!(
                "release scaffold: {} version from {} ({})",
                profile.version_source.kind(),
                profile.version_source.path(),
                profile.version
            ));
            output::out(format!(
                "  artifacts: {}",
                labels(profile.artifacts.iter().map(|artifact| artifact.label()))
            ));
            output::out(format!(
                "  publishes: {}",
                labels(profile.publishes.iter().map(|publish| publish.label()))
            ));
            if !profile.publishes.contains(&profile::Publish::CratesIo)
                && profile.publishable_packages > 1
            {
                output::out(format!(
                    "  crates.io: not scaffolded ({} publishable packages; \
                     pass --crate NAME to publish one)",
                    profile.publishable_packages
                ));
            }
            output::out(format!(
                "  {}",
                if !options.write {
                    format!("{} (rendered; pass --write to save it)", out.display())
                } else if written {
                    format!("wrote {}", out.display())
                } else {
                    format!("{} is already current", out.display())
                }
            ));
        }
        Format::Json => {
            let document = serde_json::json!({
                "path": out.display().to_string(),
                "written": written,
                "workflow": workflow,
                "profile": profile,
            });
            output::out(serde_json::to_string_pretty(&document)?);
        }
    }
    Ok(())
}

/// Joins labels for one report line, or says none were detected.
fn labels<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let collected: Vec<&str> = items.collect();
    if collected.is_empty() {
        "none".to_owned()
    } else {
        collected.join(", ")
    }
}
