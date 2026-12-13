//! Dispatch for the `cleanup` command's three passes: build-output
//! reclamation, checkout reclamation (`--worktrees`), and orphan-checkout
//! reclamation (`--orphans`).

use std::path::Path;

use anyhow::Result;

use crate::cli::CleanupArgs;
use crate::exit::UsageError;

/// Flags that only the build-output pass implements.
///
/// The checkout passes describe a different selection — worktrees or orphaned
/// checkouts — so accepting a build-tree filter there would silently widen the
/// selection instead of narrowing it.
const BUILD_ONLY_FLAGS: [&str; 5] = [
    "--worktree",
    "--keep",
    "--target-dir",
    "--include-shared",
    "--optimistic",
];

/// Routes one `do-harness cleanup` invocation to its pass.
///
/// The destructive flags are validated here rather than with clap `requires`
/// because they belong to either checkout pass, and clap cannot express "one
/// of two" on a flag.
///
/// # Errors
///
/// Returns the pass's error verbatim; exit classification stays with the
/// caller. Every usage error is raised before discovery, so a rejected
/// invocation reads nothing and removes nothing.
pub fn dispatch(root: &Path, dry_run: bool, args: &CleanupArgs) -> Result<()> {
    let checkout_pass = args.worktrees || args.orphans;
    if args.worktrees && args.orphans {
        return Err(UsageError::msg("choose one pass: --worktrees or --orphans").into());
    }
    if checkout_pass {
        reject_build_only_flags(args)?;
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

/// Refuses the build-only flags on a checkout pass.
///
/// `--worktree` reads as a restriction but the checkout passes select their
/// own candidates, so the value would be dropped and a caller asking for one
/// checkout would get every eligible one. The error names both the flag and
/// the pass that rejected it.
fn reject_build_only_flags(args: &CleanupArgs) -> Result<()> {
    let pass = if args.worktrees {
        "--worktrees"
    } else {
        "--orphans"
    };
    let supplied = [
        !args.worktree.is_empty(),
        args.keep.is_some(),
        !args.target_dir.is_empty(),
        args.include_shared,
        args.optimistic,
    ];
    if let Some(flag) = BUILD_ONLY_FLAGS
        .iter()
        .zip(supplied)
        .find_map(|(flag, supplied)| supplied.then_some(flag))
    {
        return Err(UsageError::msg(format!(
            "{flag} is only implemented for build cleanup, not {pass}"
        ))
        .into());
    }
    Ok(())
}
