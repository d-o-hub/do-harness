//! `do-harness cleanup --orphans` — reclaim checkouts of this repository that
//! are missing from the worktree registry.
//!
//! `git worktree prune` only forgets a checkout whose directory is already
//! gone, and `git worktree remove` needs a registered entry. A directory whose
//! registration was lost — a clone left beside the worktrees, a worktree
//! created by another tool, a registry entry pruned by hand — is therefore
//! invisible to both, and to `cleanup --worktrees`. This pass finds those
//! directories and reclaims only the ones it can prove disposable:
//!
//! - it must be a checkout of *this* repository: the same common git directory
//!   as the main worktree, or an origin URL one of this repository's remotes
//!   already names (a clone);
//! - it must not be the main worktree, a registered worktree, or a symlink;
//! - it must be clean: uncommitted and untracked files are never removed;
//! - its `HEAD` must be reachable from a remote-tracking branch, unless
//!   `--unmerged-checkouts` accepts that the commits exist only here;
//! - `--rescue <DIR>` packs the working tree — and, for unpushed commits, a
//!   git bundle — before anything is deleted.
//!
//! Default is a dry run; `--apply` removes only the checkouts it reported as
//! `remove`, and a branch ref is never deleted.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use super::discover::{self, Registry};
use super::guard;
use super::report;
use crate::exit::UsageError;
use crate::report::Format;

/// Options for one orphan-checkout pass.
#[derive(Debug, Clone)]
pub struct OrphanOptions {
    /// Remove what the pass proves disposable.
    pub apply: bool,
    /// Extra directories to scan (repeatable).
    pub roots: Vec<PathBuf>,
    /// Directory that receives the rescue pack of everything removed.
    pub rescue: Option<PathBuf>,
    /// Also remove clean checkouts whose head no remote names.
    pub unmerged_checkouts: bool,
    /// Text or JSON.
    pub format: Format,
}

/// One reported orphan verdict.
#[derive(Debug, Serialize)]
pub struct OrphanVerdict {
    /// Absolute checkout path.
    pub path: String,
    /// Branch name, absent on a detached head.
    pub branch: Option<String>,
    /// Short commit the checkout's `HEAD` names.
    pub head: Option<String>,
    /// Bytes under the checkout when it could be measured.
    pub bytes: u64,
    /// `remove`, `keep`, `skip`, or `protected`.
    pub action: &'static str,
    /// Why the pass reached this verdict.
    pub reason: String,
    /// What `--apply` did with the verdict, absent on a dry run.
    pub outcome: Option<&'static str>,
    /// Rescue pack written for a removed checkout.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rescue: Option<String>,
    /// Whether the head is absent from every remote-tracking branch.
    #[serde(skip)]
    pub unpushed: bool,
}

/// Runs one orphan-checkout pass.
///
/// # Errors
///
/// Returns a usage error (exit 2) when the worktree registry or a scan root
/// cannot be read, and a verification failure (exit 1) when an `--apply`
/// removal or rescue pack failed.
pub fn run(root: &Path, options: &OrphanOptions) -> Result<()> {
    let mut verdicts = plan(root, options)?;
    let applied = if options.apply {
        apply(&mut verdicts, options)
    } else {
        true
    };
    report(root, &verdicts, options)?;
    if !applied {
        bail!("cleanup --orphans: a removal failed; every failed checkout was kept");
    }
    Ok(())
}

/// Every orphan candidate and its verdict, without touching the filesystem.
fn plan(root: &Path, options: &OrphanOptions) -> Result<Vec<OrphanVerdict>> {
    let registry =
        discover::registry(root).map_err(|error| anyhow::Error::from(UsageError::wrap(error)))?;
    let main = crate::util::without_verbatim_prefix(registry.main.clone());
    let registered = registered_paths(&registry);
    let identity = RepoIdentity::read(root, &main);
    let mut verdicts = Vec::new();
    for scan_root in scan_roots(&registry, options) {
        let entries = std::fs::read_dir(&scan_root).map_err(|error| {
            anyhow::Error::from(UsageError::msg(format!(
                "cannot scan '{}': {error}",
                scan_root.display()
            )))
        })?;
        for entry in entries.flatten() {
            let path = crate::util::without_verbatim_prefix(entry.path());
            if !path.join(".git").exists() {
                continue;
            }
            if protected(&path, &main, &registered) {
                continue;
            }
            if !identity.matches(&path) {
                continue;
            }
            verdicts.push(judge(&path, options));
        }
    }
    verdicts.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(verdicts)
}

/// Directories to scan: the requested roots plus the parent of every
/// registered worktree — including the main checkout, because an orphaned
/// clone usually sits beside it.
fn scan_roots(registry: &Registry, options: &OrphanOptions) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = options.roots.clone();
    for entry in &registry.entries {
        if let Some(parent) = entry.path.parent() {
            roots.push(parent.to_path_buf());
        }
    }
    roots.sort();
    roots.dedup();
    roots
}

fn registered_paths(registry: &Registry) -> Vec<PathBuf> {
    registry
        .linked()
        .map(|entry| normalize(&crate::util::without_verbatim_prefix(entry.path.clone())))
        .collect()
}

/// The main worktree, a registered worktree, and anything that is not an
/// ordinary directory are never orphans.
fn protected(path: &Path, main: &Path, registered: &[PathBuf]) -> bool {
    if !guard::is_real_dir(path) {
        return true;
    }
    let normalized = normalize(path);
    normalized == normalize(main) || registered.contains(&normalized)
}

/// How this pass decides that a directory is a checkout of this repository.
enum RepoIdentity {
    /// The main worktree's common git directory (a linked worktree of it).
    CommonDir(PathBuf),
    /// Normalized remote URLs this repository declares.
    Urls(Vec<String>),
}

impl RepoIdentity {
    fn read(root: &Path, main: &Path) -> Self {
        let common = discover::git(root, &["rev-parse", "--git-common-dir", ".git"]).map_or_else(
            |_| main.join(".git"),
            |out| {
                let value = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                absolute(&main.join(value))
            },
        );
        let urls = discover::git(root, &["remote", "-v"]).map_or_else(
            |_| Vec::new(),
            |out| {
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(|line| line.split_whitespace().nth(1).map(normalize_url))
                    .collect::<Vec<_>>()
            },
        );
        if urls.is_empty() {
            return Self::CommonDir(common);
        }
        Self::Urls(urls)
    }

    /// Whether `path` is a checkout of this repository.
    fn matches(&self, path: &Path) -> bool {
        match self {
            Self::CommonDir(common) => {
                let Ok(out) = discover::git(path, &["rev-parse", "--git-common-dir", ".git"])
                else {
                    return false;
                };
                let found = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                normalize(&absolute(&path.join(found))) == normalize(common)
            }
            Self::Urls(urls) => {
                let Ok(out) = discover::git(path, &["remote", "-v"]) else {
                    return false;
                };
                String::from_utf8_lossy(&out.stdout).lines().any(|line| {
                    line.split_whitespace()
                        .nth(1)
                        .map(normalize_url)
                        .is_some_and(|url| urls.contains(&url))
                })
            }
        }
    }
}

/// One candidate's verdict.
fn judge(path: &Path, options: &OrphanOptions) -> OrphanVerdict {
    let bytes = guard::dir_size(path);
    let branch = text(path, &["rev-parse", "--abbrev-ref", "HEAD"]).filter(|name| name != "HEAD");
    let head = text(path, &["rev-parse", "--short", "HEAD"]);
    let mut verdict = OrphanVerdict {
        path: path.display().to_string(),
        branch,
        head,
        bytes,
        action: "keep",
        reason: String::new(),
        outcome: None,
        rescue: None,
        unpushed: false,
    };
    let Some(changes) = text(path, &["status", "--porcelain"]) else {
        "git metadata unreadable; remove it by hand".clone_into(&mut verdict.reason);
        return verdict;
    };
    if !changes.is_empty() {
        verdict.reason = format!("{} uncommitted change(s)", changes.lines().count());
        return verdict;
    }
    if verdict.head.is_none() {
        "no commit to prove; empty checkout".clone_into(&mut verdict.reason);
        return verdict;
    }
    let on_remote = text(path, &["branch", "-r", "--contains", "HEAD"])
        .is_some_and(|branches| !branches.trim().is_empty());
    if on_remote {
        verdict.action = "remove";
        "head is on a remote-tracking branch".clone_into(&mut verdict.reason);
        return verdict;
    }
    verdict.unpushed = true;
    if options.unmerged_checkouts {
        verdict.action = "remove";
        "local-only head accepted by --unmerged-checkouts".clone_into(&mut verdict.reason);
    } else {
        "head is not reachable from any remote-tracking branch".clone_into(&mut verdict.reason);
    }
    verdict
}

/// Removes every `remove` verdict, optionally after writing its rescue pack.
fn apply(verdicts: &mut [OrphanVerdict], options: &OrphanOptions) -> bool {
    let mut all_ok = true;
    for verdict in verdicts.iter_mut() {
        if verdict.action != "remove" {
            continue;
        }
        let path = PathBuf::from(&verdict.path);
        if let Some(rescue_dir) = &options.rescue {
            match rescue(verdict, rescue_dir) {
                Ok(pack) => verdict.rescue = Some(pack.display().to_string()),
                Err(error) => {
                    verdict.action = "keep";
                    verdict.reason = format!("rescue pack failed: {error:#}");
                    all_ok = false;
                    continue;
                }
            }
        }
        match std::fs::remove_dir_all(&path) {
            Ok(()) => verdict.outcome = Some("reclaimed"),
            Err(error) => {
                verdict.action = "keep";
                verdict.reason = format!("removal failed: {error}");
                all_ok = false;
            }
        }
    }
    all_ok
}

/// Packs a checkout before removal.
///
/// A removable checkout is clean by construction, so the pack carries what the
/// working tree would lose: its provenance, and a bundle with every ref when
/// the head exists only here (a clone keeps its refs inside its own directory,
/// so removing it would otherwise delete those commits).
fn rescue(verdict: &OrphanVerdict, into: &Path) -> Result<PathBuf> {
    let source = Path::new(&verdict.path);
    let name = source.file_name().map_or_else(
        || "checkout".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let pack = into.join(&name);
    std::fs::create_dir_all(&pack)
        .with_context(|| format!("cannot create rescue directory '{}'", pack.display()))?;
    let provenance = format!(
        "path: {}\nbranch: {}\nhead: {}\nunpushed: {}\n",
        verdict.path,
        verdict.branch.as_deref().unwrap_or("HEAD"),
        verdict.head.as_deref().unwrap_or("unknown"),
        verdict.unpushed
    );
    std::fs::write(pack.join("checkout.txt"), provenance)
        .with_context(|| format!("cannot write the provenance of '{}'", source.display()))?;
    if verdict.unpushed {
        let bundle = pack.join("refs.bundle");
        let bundle_arg = bundle
            .to_str()
            .context("the rescue directory is not valid UTF-8")?;
        discover::git(source, &["bundle", "create", bundle_arg, "--all"])
            .with_context(|| format!("cannot bundle the refs of '{}'", source.display()))?;
    }
    Ok(pack)
}

fn report(root: &Path, verdicts: &[OrphanVerdict], options: &OrphanOptions) -> Result<()> {
    match options.format {
        Format::Json => {
            let document = report::PassReport {
                schema_version: report::SCHEMA_VERSION,
                pass: report::PASS_ORPHANS,
                root: root.display().to_string(),
                generated_at_unix: super::now_unix(),
                dry_run: !options.apply,
                base: None,
                verdicts,
            };
            println!("{}", serde_json::to_string_pretty(&document)?);
        }
        Format::Text => {
            if verdicts.is_empty() {
                println!("cleanup --orphans: no orphaned checkouts");
                return Ok(());
            }
            for verdict in verdicts {
                let branch = verdict.branch.as_deref().unwrap_or("HEAD");
                println!(
                    "{} {} [{branch}] {} ({})",
                    verdict.action,
                    verdict.path,
                    human(verdict.bytes),
                    describe(verdict)
                );
            }
            let removable: Vec<&OrphanVerdict> = verdicts
                .iter()
                .filter(|verdict| verdict.action == "remove")
                .collect();
            let bytes: u64 = removable.iter().map(|verdict| verdict.bytes).sum();
            let kept = verdicts
                .iter()
                .filter(|verdict| verdict.action != "remove")
                .count();
            let total: u64 = verdicts.iter().map(|verdict| verdict.bytes).sum();
            if options.apply {
                println!(
                    "cleanup --orphans: removed {} ({} of {} across {} checkout(s))",
                    removable.len(),
                    human(bytes),
                    human(total),
                    verdicts.len()
                );
            } else {
                println!(
                    "cleanup --orphans: {} removable ({}), {kept} kept, {} checkout(s) scanned (dry run; pass --apply)",
                    removable.len(),
                    human(bytes),
                    verdicts.len()
                );
            }
        }
    }
    Ok(())
}

/// One-line explanation of a verdict, naming the `--apply` outcome when there is one.
fn describe(verdict: &OrphanVerdict) -> String {
    match verdict.outcome {
        Some(outcome) => format!("{}; {outcome}", verdict.reason),
        None => verdict.reason.clone(),
    }
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes;
    let mut divisor = 1_u64;
    let mut unit = 0;
    while value >= 1024 && unit + 1 < UNITS.len() {
        value /= 1024;
        divisor *= 1024;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        let tenths = (bytes % divisor) * 10 / divisor;
        format!("{value}.{tenths} {}", UNITS[unit])
    }
}

/// Trims `.git` and trailing slashes so a clone and its source compare equal.
fn normalize_url(url: &str) -> String {
    url.trim_end_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase()
}

/// Makes `path` absolute against `base` and resolves `.`/`..` lexically, so a
/// directory that no longer exists can still be compared.
fn absolute(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_or_else(|_| path.to_path_buf(), |cwd| cwd.join(path))
    };
    normalize(&joined)
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn text(path: &Path, args: &[&str]) -> Option<String> {
    discover::git(path, args).ok().map(|out| {
        String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_owned()
    })
}

#[cfg(test)]
#[path = "orphans_tests.rs"]
mod tests;
