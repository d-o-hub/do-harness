//! Native release preparation: `release prepare <version>` (#824).
//!
//! The managed-file sweep (#824), ported from the retired shell reference and made
//! repository-agnostic: the managed file set arrives as the `[release]` table
//! instead of a hard-coded list. Everything else is the reference's behaviour —
//! the supersedes check, idempotence, atomic mode-preserving writes, and a
//! refusal instead of a guess when an input cannot be satisfied.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use globset::{GlobBuilder, GlobMatcher};
use serde::Serialize;

use crate::config::release::{ReleaseCommand, ReleaseConfig, ReleaseTarget, ReleaseTargetKind};
use crate::report::Format;

use super::version;

mod kinds;

/// Directories never descended into while expanding a glob target.
const PRUNED: [&str; 4] = [".git", "target", "node_modules", ".do-harness"];

/// How one invocation behaves, grouped so the signature stays honest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrepareOptions {
    /// Report what would change without writing anything.
    pub dry_run: bool,
    /// Skip the declared lockfile step.
    pub no_lock: bool,
    /// Skip the declared generated-artifact step.
    pub no_man: bool,
}

/// What one preparation did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    /// The version that was asked for.
    pub version: String,
    /// The version read back from the configured targets.
    pub previous: String,
    /// True when the tree already carried `version`, so nothing was rewritten.
    pub already: bool,
    /// True when the run only reported.
    pub dry_run: bool,
    /// Repository-relative files whose content changed (or would change).
    pub changed: Vec<String>,
}

impl Outcome {
    /// Renders the report: the reference's two summary lines, or one JSON object.
    #[must_use]
    pub fn render(&self, format: Format) -> String {
        match format {
            Format::Text => {
                if self.already {
                    return format!("workspace is already at {}\n", self.version);
                }
                let mut out = if self.dry_run {
                    format!("would apply {} (was {})\n", self.version, self.previous)
                } else {
                    format!("applied {} (was {})\n", self.version, self.previous)
                };
                if self.dry_run {
                    for path in &self.changed {
                        out.push_str("  ");
                        out.push_str(path);
                        out.push('\n');
                    }
                }
                out
            }
            Format::Json => serde_json::to_string(self).unwrap_or_default() + "\n",
        }
    }
}

/// A file one target resolved to.
struct Resolved<'a> {
    path: PathBuf,
    relative: String,
    target: &'a ReleaseTarget,
}

/// Applies `version` to every configured target under `root`.
///
/// # Errors
///
/// Refuses a malformed version, a config with no targets, a target that matches
/// no file, targets that disagree about the current version, a version that does
/// not supersede it, and a declared step that fails — each with the file it came
/// from, so a broken configuration never reads as a successful release.
pub fn prepare(
    root: &Path,
    version_text: &str,
    config: &ReleaseConfig,
    options: PrepareOptions,
) -> Result<Outcome> {
    version::require_version(version_text, "the prepare argument")?;
    ensure!(
        !config.targets.is_empty(),
        "no [release] targets configured in do-harness.toml: declare the files a version is \
         written into (see docs/releasing.md, \"Cutting a release\")"
    );

    let files = resolve(root, config)?;
    let previous = current_version(&files)?;
    let already = version_text == previous;
    if !already {
        ensure!(
            !version::less(version_text, &previous),
            "'{version_text}' does not supersede the current {previous}"
        );
    }

    let mut changed = Vec::new();
    if !already {
        for resolved in &files {
            let body = std::fs::read_to_string(&resolved.path)
                .with_context(|| format!("cannot read {}", resolved.path.display()))?;
            let rewritten = kinds::rewrite(resolved.target, &body, version_text)?;
            if rewritten == body {
                continue;
            }
            changed.push(resolved.relative.clone());
            if !options.dry_run {
                write_atomically(&resolved.path, &rewritten)?;
            }
        }
    }

    if !options.dry_run {
        run_step(root, config.lockfile.as_ref(), options.no_lock, "lockfile")?;
        run_step(root, config.man_page.as_ref(), options.no_man, "man-page")?;
    }

    Ok(Outcome {
        version: version_text.to_owned(),
        previous,
        already,
        dry_run: options.dry_run,
        changed,
    })
}

/// The version the `[release]` table declares, and the file it was read from.
///
/// `release next` derives from the same source `release prepare` writes, so an
/// adopter whose single source of truth is a `VERSION` file is not forced to
/// keep a second copy of the version in `Cargo.toml`. `None` means the table
/// declares no version-bearing target, which is the signal to fall back to the
/// manifest.
///
/// # Errors
///
/// Returns the resolution and disagreement failures of `prepare` itself: a
/// target that matches nothing, an unreadable file, or two declaring targets
/// that hold different versions.
pub(crate) fn declared_version(
    root: &Path,
    config: &ReleaseConfig,
) -> Result<Option<DeclaredVersion>> {
    if !config
        .targets
        .iter()
        .any(|target| target.kind.declares_the_version())
    {
        return Ok(None);
    }
    let files = resolve(root, config)?;
    let version = current_version(&files)?;
    let declared = files
        .iter()
        .find(|file| file.target.kind.declares_the_version());
    Ok(declared.map(|file| DeclaredVersion {
        kind: file.target.kind,
        path: file.relative.clone(),
        version,
    }))
}

/// The version this checkout declares, read from `do-harness.toml` when it
/// carries a `[release]` table.
///
/// Deliberately narrower than `config::load`: `release next` and
/// `release scaffold` run in a repository that may not have adopted the harness
/// yet, so an absent policy file falls back to the manifest instead of failing
/// closed, while a malformed one still names the file it could not read.
///
/// # Errors
///
/// Returns a `do-harness.toml` that is not TOML, or a `[release]` table that does
/// not parse, naming the file.
pub(crate) fn declared_version_at(root: &Path) -> Result<Option<DeclaredVersion>> {
    let path = root.join("do-harness.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let document: toml::Value =
        toml::from_str(&text).with_context(|| format!("cannot parse {}", path.display()))?;
    let Some(release) = document.get("release") else {
        return Ok(None);
    };
    let config: ReleaseConfig = release
        .clone()
        .try_into()
        .with_context(|| format!("cannot read the [release] table of {}", path.display()))?;
    declared_version(root, &config)
}

/// The version a configured repository declares: the kind that reads it, the
/// file it lives in, and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeclaredVersion {
    /// The `[release]` kind holding the version.
    pub kind: ReleaseTargetKind,
    /// The repository-relative file it was read from.
    pub path: String,
    /// The value it holds.
    pub version: String,
}

/// Resolves every target against the tree, refusing a pattern that matches both
/// nothing and no file.
fn resolve<'a>(root: &Path, config: &'a ReleaseConfig) -> Result<Vec<Resolved<'a>>> {
    let mut files: Vec<Resolved<'a>> = Vec::new();
    let mut tree: Option<Vec<String>> = None;
    for target in &config.targets {
        for pattern in target.path.iter() {
            ensure!(
                !pattern.is_empty(),
                "a [release] target declares an empty path (kind {})",
                target.kind.as_str()
            );
            let matched = if is_glob(pattern) {
                let matcher = compile(pattern)?;
                if tree.is_none() {
                    let mut collected = Vec::new();
                    collect_files(root, root, &mut collected)?;
                    tree = Some(collected);
                }
                tree.as_deref()
                    .unwrap_or_default()
                    .iter()
                    .filter(|relative| matcher.is_match(relative.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
            } else if root.join(pattern).is_file() {
                vec![normalize(pattern)]
            } else {
                Vec::new()
            };
            ensure!(
                !matched.is_empty(),
                "[release] target '{pattern}' (kind {}) matched no file under {}",
                target.kind.as_str(),
                root.display()
            );
            for relative in matched {
                if files.iter().any(|known| known.relative == relative) {
                    continue;
                }
                files.push(Resolved {
                    path: root.join(&relative),
                    relative,
                    target,
                });
            }
        }
    }
    Ok(files)
}

/// True when `pattern` carries a glob metacharacter.
fn is_glob(pattern: &str) -> bool {
    pattern.contains(['*', '?', '['])
}

/// Compiles one pattern, failing closed on a malformed glob.
fn compile(pattern: &str) -> Result<GlobMatcher> {
    let glob = GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
        .with_context(|| format!("[release] target '{pattern}' is not a valid glob"))?;
    Ok(glob.compile_matcher())
}

/// Drops a leading `./` so a declared path and a walked path compare equal.
fn normalize(path: &str) -> String {
    path.trim_start_matches("./").to_owned()
}

/// Collects every file under `root`, relative and `/`-separated, pruning the
/// directories a version never lives in.
fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("cannot read directory {}", dir.display()))?;
    let mut entries: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if PRUNED.contains(&name.as_ref()) {
                continue;
            }
            collect_files(root, &path, out)?;
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        out.push(relative);
    }
    Ok(())
}

/// Reads the current version from the targets that declare it, requiring them to
/// agree: a tree whose manifests disagree is an inconsistency, not a baseline.
fn current_version(files: &[Resolved<'_>]) -> Result<String> {
    let mut known: Option<(String, String)> = None;
    for resolved in files
        .iter()
        .filter(|file| file.target.kind.declares_the_version())
    {
        let body = std::fs::read_to_string(&resolved.path)
            .with_context(|| format!("cannot read {}", resolved.path.display()))?;
        let value = kinds::declare_version(resolved.target.kind, &body).with_context(|| {
            format!(
                "cannot read the version from {} (kind {})",
                resolved.relative,
                resolved.target.kind.as_str()
            )
        })?;
        version::require_version(&value, &resolved.relative)?;
        match &known {
            Some((path, known_value)) if *known_value != value => bail!(
                "the [release] targets disagree about the current version: {path} says \
                 {known_value}, {} says {value}; apply the missing bump first",
                resolved.relative
            ),
            Some(_) => {}
            None => known = Some((resolved.relative.clone(), value)),
        }
    }
    match known {
        Some((_, value)) => Ok(value),
        None => bail!(
            "no [release] target declares a version: add one with kind \
             `cargo-workspace-version`, `json-version`, or `python-dunder-version`"
        ),
    }
}

/// Writes `body` beside `path`, preserving its mode, then moves it into place.
fn write_atomically(path: &Path, body: &str) -> Result<()> {
    let directory = path.parent().unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = directory.join(format!(".{name}.prepare-{}", std::process::id()));
    let permissions = std::fs::metadata(path).ok().map(|meta| meta.permissions());
    std::fs::write(&temporary, body)
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    if let Some(permissions) = permissions {
        std::fs::set_permissions(&temporary, permissions)
            .with_context(|| format!("cannot preserve the mode of {}", path.display()))?;
    }
    if std::fs::rename(&temporary, path).is_err() {
        std::fs::write(path, body).with_context(|| format!("cannot write {}", path.display()))?;
        let _ = std::fs::remove_file(&temporary);
    }
    Ok(())
}

/// Runs one declared step, unless it was skipped or none was declared.
fn run_step(root: &Path, step: Option<&ReleaseCommand>, skip: bool, label: &str) -> Result<()> {
    if skip {
        return Ok(());
    }
    let Some(step) = step else {
        return Ok(());
    };
    let (program, args) = step
        .command
        .split_first()
        .with_context(|| format!("the [release] {label} command is empty"))?;
    ensure!(
        !program.is_empty(),
        "the [release] {label} command starts with an empty program"
    );
    let output = std::process::Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .with_context(|| format!("cannot run the [release] {label} command: {program}"))?;
    ensure!(
        output.status.success(),
        "the [release] {label} command `{}` failed in {}: {}",
        step.command.join(" "),
        root.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}
