//! `do-harness cleanup --worktrees` — reclaim provably-landed worktree
//! checkouts.
//!
//! A squash merge lands the change in the base branch but leaves the branch's
//! linked worktree behind: the branch tip keeps its pre-merge commits, so
//! `git branch --merged` never lists it. This pass decides from evidence and
//! refuses anything it cannot prove, porting the retired
//! `scripts/prune-worktrees.sh`:
//!
//! - the repository's own checkout is never a candidate;
//! - a worktree with uncommitted changes is never removed;
//! - the work must be provably landed: a merged pull request for the head
//!   ref, no commits ahead of the base, a tree identical to the base, or
//!   every commit patch-equivalent upstream;
//! - removal never uses `--force`, and the branch ref is kept in every mode;
//! - a clean worktree of a local-only branch (no remote branch, no pull
//!   request) is redundant but is only removed with `--unmerged-checkouts`.
//!
//! Default is a dry run and it writes nothing — not the checkouts and not the
//! worktree registry: a stale entry is reported as `skip` and only `--apply`
//! runs `git worktree prune`, so the report always describes the state the
//! caller inspected.

use std::path::Path;

use anyhow::{Result, bail};
use serde::Serialize;

use super::discover;
use super::report;
use crate::exit::UsageError;
use crate::report::Format;

/// Default comparison ref for the landed-work evidence.
pub const DEFAULT_BASE: &str = "origin/main";

/// Options for one checkout-reclamation pass.
#[derive(Debug, Clone)]
pub struct WorktreeOptions {
    /// Act instead of reporting.
    pub apply: bool,
    /// Also drop the checkouts of clean, local-only branches.
    pub unmerged_checkouts: bool,
    /// Comparison ref for the landed-work evidence.
    pub base: String,
    /// Text or JSON.
    pub format: Format,
}

/// One reported worktree verdict.
#[derive(Debug, Serialize)]
pub struct WorktreeVerdict {
    /// Absolute worktree path.
    pub worktree: String,
    /// Branch name when the worktree is on a branch.
    pub branch: Option<String>,
    /// `remove`, `detach`, `keep`, or `skip`.
    pub action: &'static str,
    /// Why the pass reached this verdict.
    pub reason: String,
    /// What `--apply` did with the verdict, absent on a dry run.
    pub outcome: Option<&'static str>,
}

/// Runs one checkout-reclamation pass.
///
/// # Errors
///
/// Returns a usage error (exit 2) when the base ref or the worktree registry
/// cannot be read, and a verification failure (exit 1) when an `--apply`
/// removal failed.
pub fn run(root: &Path, options: &WorktreeOptions) -> Result<()> {
    let base_arg = format!("{}^{{commit}}", options.base);
    discover::git(root, &["rev-parse", "--verify", "--quiet", &base_arg])
        .map_err(|error| {
            UsageError::msg(format!(
                "base ref '{}' does not resolve; fetch first: {error}",
                options.base
            ))
        })
        .map_err(anyhow::Error::from)?;
    let registry =
        discover::registry(root).map_err(|error| anyhow::Error::from(UsageError::wrap(error)))?;
    let merged_heads = merged_pr_heads(root);
    let mut verdicts = Vec::new();
    for entry in registry.linked() {
        let path = crate::util::without_verbatim_prefix(entry.path.clone());
        if !path.is_dir() {
            verdicts.push(skip(
                &path,
                entry,
                "missing directory; --apply prunes the stale registry entry",
            ));
            continue;
        }
        if entry.locked.is_some() {
            verdicts.push(skip(&path, entry, "locked worktree"));
            continue;
        }
        let dirty = dirty_count(&path).unwrap_or(usize::MAX);
        if dirty != 0 {
            verdicts.push(keep(
                &path,
                entry,
                &format!("{dirty} uncommitted change(s)"),
            ));
            continue;
        }
        match landed_evidence(&path, entry, &options.base, &merged_heads) {
            Some(evidence) => verdicts.push(remove(&path, entry, &evidence)),
            None => verdicts.push(kept_unmerged(root, &path, entry, options)),
        }
    }
    // `git worktree prune` mutates the registry, so it belongs to the apply leg
    // only: a dry run that deregistered the entries it reports makes the report
    // describe a state the caller never saw, which is what issue #751 measured.
    let applied = if options.apply {
        let all_ok = apply(root, &mut verdicts);
        discover::git(root, &["worktree", "prune"])?;
        all_ok
    } else {
        false
    };
    report(root, &verdicts, options, applied)?;
    Ok(())
}

fn skip(path: &Path, entry: &discover::Entry, reason: &str) -> WorktreeVerdict {
    WorktreeVerdict {
        worktree: path.display().to_string(),
        branch: entry.branch.clone(),
        action: "skip",
        reason: reason.to_owned(),
        outcome: None,
    }
}

fn keep(path: &Path, entry: &discover::Entry, reason: &str) -> WorktreeVerdict {
    WorktreeVerdict {
        worktree: path.display().to_string(),
        branch: entry.branch.clone(),
        action: "keep",
        reason: reason.to_owned(),
        outcome: None,
    }
}

fn remove(path: &Path, entry: &discover::Entry, reason: &str) -> WorktreeVerdict {
    WorktreeVerdict {
        worktree: path.display().to_string(),
        branch: entry.branch.clone(),
        action: "remove",
        reason: reason.to_owned(),
        outcome: None,
    }
}

fn dirty_count(path: &Path) -> Result<usize> {
    let output = discover::git(path, &["status", "--porcelain"])?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count())
}

/// The proven-landed evidence for one worktree, or `None` when unproven.
fn landed_evidence(
    path: &Path,
    entry: &discover::Entry,
    base: &str,
    merged_heads: &[String],
) -> Option<String> {
    if let Some(branch) = &entry.branch {
        if merged_heads.iter().any(|head| head == branch) {
            return Some(format!("merged pull request for {branch}"));
        }
    }
    let ahead = String::from_utf8_lossy(
        &discover::git(path, &["rev-list", "--count", &format!("{base}..HEAD")])
            .ok()?
            .stdout,
    )
    .trim()
    .to_owned();
    if ahead == "0" {
        return Some(format!("no commits ahead of {base}"));
    }
    let tree_diff = String::from_utf8_lossy(
        &discover::git(path, &["diff", "--stat", &format!("{base}...HEAD")])
            .ok()?
            .stdout,
    )
    .trim()
    .to_owned();
    if tree_diff.is_empty() {
        return Some(format!("tree identical to {base}"));
    }
    let unapplied =
        String::from_utf8_lossy(&discover::git(path, &["cherry", base, "HEAD"]).ok()?.stdout)
            .lines()
            .filter(|line| line.starts_with('+'))
            .count();
    if unapplied == 0 {
        return Some("every commit patch-equivalent upstream".to_owned());
    }
    None
}

fn kept_unmerged(
    root: &Path,
    path: &Path,
    entry: &discover::Entry,
    options: &WorktreeOptions,
) -> WorktreeVerdict {
    let Some(branch) = &entry.branch else {
        return keep(path, entry, "detached HEAD; work not provably landed");
    };
    let remote_branch = discover::git(root, &["ls-remote", "--heads", "origin", branch])
        .is_ok_and(|out| !String::from_utf8_lossy(&out.stdout).trim().is_empty());
    let has_pr = crate::gh::try_output(
        root,
        &[
            "pr", "list", "--head", branch, "--state", "all", "--limit", "1", "--json", "number",
        ],
        "pr list",
    )
    .is_ok_and(|(out, _)| {
        serde_json::from_slice::<serde_json::Value>(&out.stdout)
            .is_ok_and(|value| value.as_array().is_some_and(|items| !items.is_empty()))
    });
    if options.unmerged_checkouts && !remote_branch && !has_pr {
        return WorktreeVerdict {
            worktree: path.display().to_string(),
            branch: entry.branch.clone(),
            action: "detach",
            reason: format!("local-only; checkout removed, branch {branch} kept"),
            outcome: None,
        };
    }
    keep(
        path,
        entry,
        &format!("work not provably landed (branch {branch} has a remote ref or pull request)"),
    )
}

/// Merged pull-request head refs, when `gh` is usable. Missing tooling
/// degrades to the commit/tree tests instead of failing the report.
fn merged_pr_heads(root: &Path) -> Vec<String> {
    crate::gh::try_output(
        root,
        &[
            "pr",
            "list",
            "--state",
            "merged",
            "--limit",
            "500",
            "--json",
            "headRefName",
        ],
        "pr list merged",
    )
    .ok()
    .and_then(|(out, _)| serde_json::from_slice::<serde_json::Value>(&out.stdout).ok())
    .and_then(|value| {
        value.as_array().map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.get("headRefName")
                        .and_then(|name| name.as_str())
                        .map(String::from)
                })
                .collect()
        })
    })
    .unwrap_or_default()
}

/// Applies the report's verdicts; removal never uses `--force` and the
/// branch ref is kept in every mode.
fn apply(root: &Path, verdicts: &mut [WorktreeVerdict]) -> bool {
    let mut all_ok = true;
    for verdict in verdicts.iter_mut() {
        if !matches!(verdict.action, "remove" | "detach") {
            continue;
        }
        match discover::git(root, &["worktree", "remove", &verdict.worktree]) {
            Ok(_) => verdict.outcome = Some("reclaimed"),
            Err(error) => {
                verdict.action = "keep";
                verdict.reason = format!("removal failed: {error:#}");
                all_ok = false;
            }
        }
    }
    all_ok
}

fn report(
    root: &Path,
    verdicts: &[WorktreeVerdict],
    options: &WorktreeOptions,
    applied_ok: bool,
) -> Result<()> {
    match options.format {
        Format::Json => {
            let document = report::PassReport {
                schema_version: report::SCHEMA_VERSION,
                pass: report::PASS_WORKTREES,
                root: root.display().to_string(),
                generated_at_unix: super::now_unix(),
                dry_run: !options.apply,
                base: Some(options.base.clone()),
                verdicts,
            };
            println!("{}", serde_json::to_string_pretty(&document)?);
        }
        Format::Text => {
            if verdicts.is_empty() {
                println!("cleanup --worktrees: no linked worktrees");
                return Ok(());
            }
            for verdict in verdicts {
                let branch = verdict.branch.as_deref().unwrap_or("HEAD");
                println!(
                    "{} {} [{branch}] ({})",
                    verdict.action,
                    verdict.worktree,
                    describe(verdict)
                );
            }
            let removed = verdicts.iter().filter(|v| v.action == "remove").count();
            let detached = verdicts.iter().filter(|v| v.action == "detach").count();
            let kept = verdicts.iter().filter(|v| v.action == "keep").count();
            let skipped = verdicts.iter().filter(|v| v.action == "skip").count();
            if options.apply {
                println!(
                    "cleanup --worktrees: removed {removed}, detached {detached}, kept {kept}, skipped {skipped}"
                );
            } else {
                println!(
                    "cleanup --worktrees: {removed} removable, {detached} detachable, {kept} kept, {skipped} skipped (dry run; pass --apply)"
                );
            }
        }
    }
    if !applied_ok && options.apply {
        bail!("cleanup --worktrees: a removal failed; every failed worktree was kept");
    }
    Ok(())
}

/// One-line explanation of a verdict, naming the `--apply` outcome when there is one.
fn describe(verdict: &WorktreeVerdict) -> String {
    match verdict.outcome {
        Some(outcome) => format!("{}; {outcome}", verdict.reason),
        None => verdict.reason.clone(),
    }
}

#[cfg(test)]
#[path = "worktrees_tests.rs"]
mod tests;
