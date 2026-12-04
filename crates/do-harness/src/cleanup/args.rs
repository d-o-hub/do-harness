//! Dispatch for the `cleanup` command's three passes: build-output
//! reclamation, checkout reclamation (`--worktrees`), and orphan-checkout
//! reclamation (`--orphans`).

use std::path::Path;

use anyhow::Result;

use crate::cli::CleanupArgs;
use crate::exit::UsageError;

/// Routes one `do-harness cleanup` invocation to its pass.
///
/// The destructive flags are validated here rather than with clap `requires`
/// because they belong to either checkout pass, and clap cannot express "one
/// of two" on a flag.
///
/// # Errors
///
/// Returns the pass's error verbatim; exit classification stays with the
/// caller.
pub fn dispatch(root: &Path, dry_run: bool, args: &CleanupArgs) -> Result<()> {
    let checkout_pass = args.worktrees || args.orphans;
    if args.worktrees && args.orphans {
        return Err(UsageError::msg("choose one pass: --worktrees or --orphans").into());
    }
    if args.apply && !checkout_pass {
        return Err(UsageError::msg("--apply needs --worktrees or --orphans").into());
    }
    if args.unmerged_checkouts && !checkout_pass {
        return Err(UsageError::msg("--unmerged-checkouts needs --worktrees or --orphans").into());
    }
    if args.rescue.is_some() && !args.orphans {
        return Err(UsageError::msg("--rescue needs --orphans").into());
    }
    if !args.scan_root.is_empty() && !args.orphans {
        return Err(UsageError::msg("--scan-root needs --orphans").into());
    }
    if args.orphans {
        return super::orphans::run(
            root,
            &super::orphans::OrphanOptions {
                apply: args.apply && !dry_run,
                roots: args.scan_root.clone(),
                rescue: args.rescue.clone(),
                unmerged_checkouts: args.unmerged_checkouts,
                format: args.format,
            },
        );
    }
    if args.worktrees {
        return super::worktrees::run(
            root,
            &super::worktrees::WorktreeOptions {
                apply: args.apply && !dry_run,
                unmerged_checkouts: args.unmerged_checkouts,
                base: args
                    .base
                    .clone()
                    .unwrap_or_else(|| super::worktrees::DEFAULT_BASE.to_owned()),
                format: args.format,
            },
        );
    }
    super::run(
        root,
        &super::Options {
            dry_run,
            format: args.format,
            keep: args.keep,
            worktrees: args.worktree.clone(),
            target_dirs: args.target_dir.clone(),
            include_shared: args.include_shared,
            optimistic: args.optimistic,
        },
    )
}
