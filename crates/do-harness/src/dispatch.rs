//! CLI dispatch: resolve the workspace root and route each subcommand.
//!
//! Extracted from `main.rs` so the binary's entrypoint stays a thin shell and
//! the dispatch table is not a second, unrelated responsibility on the same
//! file.

use anyhow::Context;
use std::path::{Path, PathBuf};

use clap::CommandFactory;

use crate::cli::{Cli, Command, DoctorAction};
use crate::{
    CliError, ci_explain, commands, config, design_review, distill, distill_strikes, doctor, dora,
    eval, exit, explain, feedback, init, invariants, learn, loc, man, metrics, overlap, pr, report,
    revalidate, skills, split, status, telemetry,
};

/// Executes the parsed CLI, classifying every failure into an exit code.
pub async fn run(cli: Cli) -> Result<(), CliError> {
    // Commands below never touch a workspace root: they print metadata or
    // generate assets, so they must work outside a configured repository.
    match &cli.command {
        Command::Version { format } => {
            commands::print_version(*format);
            return Ok(());
        }
        Command::Compliance { framework, format } => {
            commands::print_compliance_filtered(framework.as_deref(), *format);
            return Ok(());
        }
        Command::Completions { shell } => {
            let mut cmd = Cli::command();
            clap_complete::generate(*shell, &mut cmd, "do-harness", &mut std::io::stdout());
            return Ok(());
        }
        Command::Man { dir } => {
            man::render_page(dir)?;
            return Ok(());
        }
        _ => {}
    }

    let root = resolve_root(&cli)?;
    do_harness_db::root::validate_state_paths(&root).map_err(|e| CliError::Usage(e.into()))?;

    // An explicitly targeted directory selects exactly `<root>/do-harness.toml`
    // as a required explicit file: it must not silently fall back to the
    // built-in pack, nor to a policy discovered from the invocation cwd. With
    // neither override, implicit discovery and the built-in default remain.
    let config_path = cli
        .config
        .clone()
        .or_else(|| cli.root.as_ref().map(|_| root.join("do-harness.toml")));

    route(&root, config_path, cli).await
}

/// Resolves the workspace root for the subcommand that was asked to run.
fn resolve_root(cli: &Cli) -> Result<PathBuf, CliError> {
    let resolved = match &cli.command {
        Command::Init { .. } => commands::init_target(cli.root.as_deref()).map_err(CliError::Usage),
        Command::Pr { .. }
        | Command::CiExplain { .. }
        | Command::Sync { .. }
        | Command::DesignReview { .. } => {
            pr::command::resolve_root(cli.root.as_deref()).map_err(CliError::Usage)
        }
        _ => commands::resolve_root(cli.root.as_deref()).map_err(CliError::Usage),
    }?;
    resolved
        .canonicalize()
        .map(crate::util::without_verbatim_prefix)
        .with_context(|| format!("failed to resolve workspace root {}", resolved.display()))
        .map_err(CliError::Usage)
}

#[path = "route.rs"]
mod route;
pub(crate) use route::route;
