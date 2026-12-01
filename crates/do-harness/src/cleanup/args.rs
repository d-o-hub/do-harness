//! Dispatch for the `cleanup` command's two passes: build-output reclamation
//! and checkout reclamation (`--worktrees`).

use std::path::Path;

use anyhow::Result;

use crate::cli::CleanupArgs;

/// Routes one `do-harness cleanup` invocation to its pass.
///
/// # Errors
///
/// Returns the pass's error verbatim; exit classification stays with the
/// caller.
pub fn dispatch(root: &Path, dry_run: bool, args: &CleanupArgs) -> Result<()> {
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
