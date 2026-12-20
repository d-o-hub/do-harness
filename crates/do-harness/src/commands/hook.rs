//! Hook management commands: `hook install/uninstall/status/diff`.
//!
//! Split out of `commands.rs` so that file stays under the 450-line
//! decomposition threshold; the `commands` re-export keeps the call sites in
//! `main.rs` unchanged.

use std::path::Path;

use anyhow::Result;

use crate::cli::HookAction;
use crate::doctor::describe_binary;
use crate::report::Format;
use crate::{config, hooks};

/// Prints the first line where an installed managed hook diverges from its
/// template body (line-based comparison; no LCS).
fn print_first_difference(name: &str, installed: &str, expected: &str) {
    let installed_lines: Vec<&str> = installed.lines().collect();
    let expected_lines: Vec<&str> = expected.lines().collect();
    let max = installed_lines.len().max(expected_lines.len());
    for idx in 0..max {
        let actual = installed_lines.get(idx).copied();
        let template = expected_lines.get(idx).copied();
        if actual != template {
            println!("  {name}: first difference at line {}", idx + 1);
            println!("    installed: {}", actual.unwrap_or("<end of file>"));
            println!("    template:  {}", template.unwrap_or("<end of file>"));
            return;
        }
    }
    println!("  {name}: content differs only by trailing bytes");
}

/// Dispatches hook management using the configured sensor split.
#[allow(clippy::too_many_lines)]
pub async fn hook(
    root: &Path,
    config_path: Option<&Path>,
    action: HookAction,
    dry_run: bool,
) -> Result<()> {
    let git_dir = hooks::find_git_dir(root)?;
    match action {
        HookAction::Install { force } => {
            let (target, _) = hooks::get_effective_hooks_dir(&git_dir, root);
            if dry_run {
                println!(
                    "Dry run: would install managed git hooks in {}",
                    target.display()
                );
                return Ok(());
            }
            let cfg = config::load(root, config_path).await?;
            let target = hooks::install(
                &git_dir,
                root,
                &cfg.hooks.pre_commit,
                &cfg.hooks.pre_push,
                force,
            )?;
            println!("Installed managed git hooks in {}", target.display());
        }
        HookAction::Uninstall => {
            if dry_run {
                println!("Dry run: would remove managed hooks");
                return Ok(());
            }
            hooks::uninstall(&git_dir, root)?;
            println!("Removed managed hooks");
        }
        HookAction::Status { format } => {
            let status = hooks::status(&git_dir, root);
            match format {
                Format::Text => {
                    let format_hook = |owner: hooks::HookOwner, shadowed: bool| -> String {
                        let cfg = status.core_hooks_path.as_deref();
                        if shadowed && owner == hooks::HookOwner::Absent {
                            return cfg.map_or_else(
                                || "installed (shadowed)".to_string(),
                                |cfg| format!("installed (shadowed by core.hooksPath={cfg})"),
                            );
                        }
                        match owner {
                            hooks::HookOwner::Managed => "installed".to_string(),
                            hooks::HookOwner::PreCommit => "delegated to pre-commit".to_string(),
                            hooks::HookOwner::HooksPath => cfg.map_or_else(
                                || "delegated".to_string(),
                                |cfg| format!("delegated to core.hooksPath={cfg}"),
                            ),
                            hooks::HookOwner::Foreign => "foreign".to_string(),
                            hooks::HookOwner::Absent => "absent".to_string(),
                        }
                    };
                    println!(
                        "pre-commit: {}  pre-push: {}  commit-msg: {}  pre-merge-commit: {}  binary: {} ({})",
                        format_hook(status.ownership.pre_commit, status.pre_commit_shadowed),
                        format_hook(status.ownership.pre_push, status.pre_push_shadowed),
                        format_hook(status.ownership.commit_msg, status.commit_msg_shadowed),
                        format_hook(
                            status.ownership.pre_merge_commit,
                            status.pre_merge_commit_shadowed
                        ),
                        describe_binary(&status.binary),
                        if status.binary.present() {
                            "present"
                        } else {
                            "missing"
                        }
                    );
                }
                Format::Json => {
                    let json = serde_json::json!({
                        "pre_commit": status.pre_commit,
                        "pre_push": status.pre_push,
                        "commit_msg": status.commit_msg,
                        "pre_merge_commit": status.pre_merge_commit,
                        "pre_commit_shadowed": status.pre_commit_shadowed,
                        "pre_push_shadowed": status.pre_push_shadowed,
                        "commit_msg_shadowed": status.commit_msg_shadowed,
                        "pre_merge_commit_shadowed": status.pre_merge_commit_shadowed,
                        "satisfied": status.is_all_satisfied(),
                        "ownership": {
                            "pre_commit": status.ownership.pre_commit.as_str(),
                            "pre_push": status.ownership.pre_push.as_str(),
                            "commit_msg": status.ownership.commit_msg.as_str(),
                            "pre_merge_commit": status.ownership.pre_merge_commit.as_str()
                        },
                        "core_hooks_path": status.core_hooks_path,
                        "hooks_dir": status.hooks_dir.display().to_string(),
                        "binary_present": status.binary.present(),
                        "binary_source": describe_binary(&status.binary)
                    });
                    println!("{json}");
                }
            }
            if !status.binary.present() {
                anyhow::bail!(
                    "do-harness binary missing at {}; build it or set DO_HARNESS_BIN",
                    status.binary.path().display()
                );
            }
            if !status.is_all_satisfied() {
                if status.is_shadowed() {
                    eprintln!(
                        "hint: managed hooks are shadowed by core.hooksPath; run `do-harness hook install` to install into the configured directory or unset core.hooksPath"
                    );
                } else if hooks::ownership::has_pre_commit_config(root) {
                    eprintln!(
                        "hint: this repository delegates git hooks to the pre-commit framework; run `pre-commit install --hook-type pre-commit --hook-type pre-push --hook-type commit-msg --hook-type pre-merge-commit` to install them"
                    );
                } else {
                    eprintln!("hint: run `do-harness hook install` to (re)install managed hooks");
                }
            }
        }
        HookAction::Guard => {
            // Fail closed: a guard that cannot read the branch must not report
            // the branch as safe.
            let cfg = config::load(root, config_path).await?;
            let branch = crate::branch_guard::current_branch(root)?;
            if let Some(message) =
                crate::branch_guard::refusal(branch.as_deref(), &cfg.hooks.protected_branches)
            {
                anyhow::bail!("{message}");
            }
        }
        HookAction::Diff => {
            // Compare installed hook content against the bodies `hook install`
            // would write now; marker presence alone cannot detect a stale or
            // hand-edited managed hook.
            let cfg = config::load(root, config_path).await?;
            let status = hooks::status(&git_dir, root);
            let expected = crate::hook_script::expected_hooks(
                &cfg.hooks.pre_commit,
                &cfg.hooks.pre_push,
                crate::hook_script::pre_push_range_selection(root),
            );
            let mut differences: Vec<(&str, Option<String>)> = Vec::new();
            for (name, body) in &expected {
                let path = status.hooks_dir.join(name);
                match std::fs::read_to_string(&path) {
                    Ok(installed) if installed == *body => {}
                    Ok(installed) => differences.push((name, Some(installed))),
                    Err(_) => differences.push((name, None)),
                }
            }
            if differences.is_empty() {
                println!("Hooks match installed templates.");
            } else {
                println!("One or more hooks differ or are missing:");
                for (name, installed) in &differences {
                    match installed {
                        Some(installed) => {
                            let template = expected
                                .iter()
                                .find(|(expected_name, _)| expected_name == name)
                                .map(|(_, body)| body.as_str())
                                .unwrap_or_default();
                            print_first_difference(name, installed, template);
                        }
                        None => println!("  {name}: missing"),
                    }
                }
                if status.is_shadowed() {
                    eprintln!(
                        "hint: managed hooks are shadowed by core.hooksPath; run `do-harness hook install` to install into the configured directory or unset core.hooksPath"
                    );
                } else {
                    eprintln!("hint: run `do-harness hook install` to (re)install managed hooks");
                }
                anyhow::bail!("managed hooks are out of date");
            }
        }
    }
    Ok(())
}
