//! `do-harness release scaffold` (#916): generate an adopter's release workflow.
//!
//! Issue #916 records what adopting this repository's release automation in
//! another repository costs: thousands of lines of YAML to copy, and five
//! adaptation points — the version source, the build artifacts, the publish
//! destinations, the CLI bootstrap, and the consumer groups — each of which is
//! easy to get wrong silently. This command answers that with a generator
//! instead of a copy: it reads the adopter's characteristics from its checkout,
//! renders the workflows, the runbook, and the `[release]` table from those
//! facts, and refuses rather than guessing when the checkout says nothing it can
//! act on.
//!
//! Two properties are deliberate. The generated surfaces name no repository:
//! every identity is a `GitHub` expression evaluated at run time, so the same
//! generator is correct in any repository, and the one place that names the tool
//! itself is the install line an adopter needs to fetch the binary. And an
//! existing file is never overwritten without `--force`: these files are meant
//! to be edited, so a second run reports what it found instead of replacing a
//! maintainer's work.

mod detect;
mod render;
mod self_test;

use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::release::prepare::declared_version_at;
use crate::report::Format;

pub use detect::{
    Ecosystem, Overrides, PublishTarget, VersionSource, parse_publish, parse_version_source,
};
use render::PlannedFile;
use std::fmt::Write as _;

/// What one invocation should do.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Overwrite a file whose content differs from the rendered one.
    pub force: bool,
    /// Report what would change without writing anything.
    pub dry_run: bool,
    /// The caller's replacements for anything detection got wrong or cannot see.
    pub overrides: detect::Overrides,
}

/// What happened to one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Action {
    /// The file did not exist and was written.
    #[serde(rename = "created")]
    Created,
    /// The file existed and the generated block was appended to it.
    #[serde(rename = "appended")]
    Appended,
    /// The file existed, differed, and was replaced under `--force`.
    #[serde(rename = "overwritten")]
    Overwritten,
    /// The file already carried exactly this content.
    #[serde(rename = "unchanged")]
    Unchanged,
    /// The file was left alone, and `reason` says why.
    #[serde(rename = "skipped")]
    Skipped,
}

impl Action {
    /// The spelling the report uses.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Appended => "appended",
            Self::Overwritten => "overwritten",
            Self::Unchanged => "unchanged",
            Self::Skipped => "skipped",
        }
    }

    /// True when the run left the file as it found it.
    #[must_use]
    fn untouched(self) -> bool {
        matches!(self, Self::Unchanged | Self::Skipped)
    }

    /// The spelling a dry run uses: the action it would have taken.
    #[must_use]
    fn as_conditional(self) -> &'static str {
        match self {
            Self::Created => "would create",
            Self::Appended => "would append",
            Self::Overwritten => "would overwrite",
            Self::Unchanged => "unchanged",
            Self::Skipped => "skipped",
        }
    }
}

/// One generated file's fate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileOutcome {
    /// Repository-relative path.
    pub path: String,
    /// What the run did to it.
    pub action: Action,
    /// Why a skipped file was skipped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// What one scaffold run did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    /// The version source the generated artifacts use.
    pub version: VersionSource,
    /// Version-bearing files found but not chosen.
    pub alternatives: Vec<VersionSource>,
    /// Ecosystems the workflows build.
    pub ecosystems: Vec<Ecosystem>,
    /// Build targets, empty when one artifact needs no matrix.
    pub targets: Vec<String>,
    /// Where the release publishes.
    pub publishes: Vec<PublishTarget>,
    /// Every file the run created, changed, or left alone.
    pub files: Vec<FileOutcome>,
    /// True when the run only reported.
    pub dry_run: bool,
}

impl Outcome {
    /// Renders the report: a summary per detected fact, one line per file.
    #[must_use]
    pub fn render(&self, format: Format) -> String {
        match format {
            Format::Json => serde_json::to_string(self).unwrap_or_default() + "\n",
            Format::Text => self.render_text(),
        }
    }

    /// The `key=value`-free prose shape a reader scans in a terminal.
    fn render_text(&self) -> String {
        let mut out = String::new();
        let ecosystems: Vec<&str> = self
            .ecosystems
            .iter()
            .map(|ecosystem| ecosystem.as_str())
            .collect();
        let _ = write!(
            out,
            "repository: {}\nversion: {} ({} {})\n",
            ecosystems.join(", "),
            self.version.version,
            self.version.path,
            self.version.kind.as_str()
        );
        for alternative in &self.alternatives {
            let _ = writeln!(
                out,
                "also detected: {} ({} {})",
                alternative.path,
                alternative.kind.as_str(),
                alternative.version
            );
        }
        if !self.targets.is_empty() {
            let _ = writeln!(out, "build targets: {}", self.targets.join(", "));
        }
        let publishes: Vec<&str> = self
            .publishes
            .iter()
            .map(|publish| publish.as_str())
            .collect();
        let _ = writeln!(out, "publish: {}", publishes.join(", "));
        for file in &self.files {
            let verb = if self.dry_run {
                file.action.as_conditional()
            } else {
                file.action.as_str()
            };
            let _ = write!(out, "{verb} {}", file.path);
            if let Some(reason) = &file.reason {
                let _ = write!(out, " ({reason})");
            }
            out.push('\n');
        }
        out
    }
}

/// Renders the adopter's artifacts and writes the ones it may write.
///
/// # Errors
///
/// Returns the detection refusal (an unsupported stack, no version source, an
/// unknown override) and any write failure, each naming the file it concerns.
pub fn scaffold(root: &Path, options: &Options) -> Result<Outcome> {
    let declared = declared_version_at(root)?;
    let detection = detect::detect(root, declared.as_ref(), &options.overrides)?;
    let planned = render::plan(root, &detection)?;
    ensure!(!planned.is_empty(), "the scaffold rendered no file");

    let mut files = Vec::new();
    for file in planned {
        files.push(apply(root, &file, options)?);
    }
    Ok(Outcome {
        version: detection.version,
        alternatives: detection.alternatives,
        ecosystems: detection.ecosystems,
        targets: detection.targets,
        publishes: detection.publishes,
        files,
        dry_run: options.dry_run,
    })
}

/// Writes one planned file, or reports why it left it alone.
fn apply(root: &Path, file: &PlannedFile, options: &Options) -> Result<FileOutcome> {
    if let Some(reason) = &file.skip {
        return Ok(FileOutcome {
            path: file.path.clone(),
            action: Action::Skipped,
            reason: Some(reason.clone()),
        });
    }
    let path = root.join(&file.path);
    let existing = std::fs::read_to_string(&path).ok();
    let outcome = |action, reason: Option<String>| FileOutcome {
        path: file.path.clone(),
        action,
        reason,
    };

    let (action, body) = match (&existing, file.append) {
        (_, true) => {
            let body = match &existing {
                Some(text) if text.is_empty() => file.body.clone(),
                Some(text) => format!("{}\n{}", text.trim_end_matches('\n'), file.body),
                None => file.body.clone(),
            };
            let action = if existing.is_none() {
                Action::Created
            } else {
                Action::Appended
            };
            (action, body)
        }
        (None, false) => (Action::Created, file.body.clone()),
        (Some(text), false) if *text == file.body => (Action::Unchanged, String::new()),
        (Some(_), false) if !options.force => (Action::Skipped, String::new()),
        (Some(_), false) => (Action::Overwritten, file.body.clone()),
    };

    if action == Action::Skipped {
        return Ok(outcome(
            action,
            Some("already exists; pass --force to overwrite".to_owned()),
        ));
    }
    if action.untouched() || options.dry_run {
        return Ok(outcome(action, None));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    std::fs::write(&path, body).with_context(|| format!("cannot write {}", path.display()))?;
    Ok(outcome(action, None))
}

/// Hermetic can-fail proofs for detection, rendering, and the write rules: run
/// it in any repository. Nothing touches the network or the checkout.
///
/// # Errors
///
/// Returns the error naming the proof that failed.
pub fn self_test() -> Result<()> {
    self_test::run()?;
    println!(
        "release scaffold self-test OK (reads the Cargo workspace, single-crate, VERSION, \
         package.json, and Python version sources, renders workflows that parse as YAML and carry \
         the detected facts, names the tool's repository only on the install line, leaves an \
         edited file alone without --force, and refuses an unsupported or versionless checkout)"
    );
    Ok(())
}
