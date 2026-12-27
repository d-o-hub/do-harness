//! `do-harness init`: scaffold a harness workspace in a consumer repository.
//!
//! Init is evidence-driven: it detects what the repository is, probes the
//! candidate sensors' tooling, generates a contract containing only proven
//! signals, then executes that contract once. A red baseline is surfaced
//! (and fails the command) instead of presenting the repository as ready.
//!
//! Note on safety guidance: Scaffolding or importing/pinning a safety skill
//! (such as local context sanitization from `.agents/skills-manifest.toml`)
//! installs feedforward guidance (markdown rules and instructions) for agents and
//! developers in `.agents/skills/`. It does not prove that the adopting application
//! actually routes prompts or data through the referenced runtime control.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

pub mod baseline;
pub(crate) mod config_gen;
mod context_sanitization;
pub mod detect;
pub mod diagnostic;
mod gitignore;
pub mod go;
pub mod go_manifest;
pub mod inspect;
pub mod node;
pub mod node_manifest;
pub mod python;
pub mod python_manifest;
pub mod report;
mod scaffold;
mod skills;
pub(crate) use skills::refresh_skill_creator_validator;
mod web;
use scaffold::{
    scaffold_crate, scaffold_go_scripts, scaffold_python_scripts, scaffold_scripts,
    scaffold_shared_scripts, write_if_absent,
};

pub use baseline::{Baseline, BaselineState};
pub use detect::{Candidate, CandidateStatus};
pub use inspect::run_inspect;
pub use report::print_report;

/// Target language for the scaffolded sensor pack.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, serde::Serialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Rust sensor pack (fmt/check/clippy/test/loc) plus check scripts.
    #[default]
    Rust,
    /// No built-in sensors; commented sensor stubs to fill in.
    Generic,
    /// Web UI sensor pack: viewport text audit, axe accessibility, and
    /// console noise sensors (Playwright runners plus the shipped
    /// `scripts/web-ui/` audit library).
    Web,
    /// Node/Web JS/TS language pack (typecheck, lint, test, build).
    Node,
    /// Python language pack (ruff lint/format, optional typecheck, pytest).
    Python,
    /// Go language pack (gofmt, go vet/test, optional staticcheck).
    Go,
}

/// Options for [`init_workspace`].
///
/// Each boolean maps 1:1 to an independent CLI flag (`--force`, `--no-seed`,
/// `--minimal`, `--no-gitignore`); they are not a state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub struct InitOpts {
    /// Explicit language pack; `None` detects it from the repository.
    pub language: Option<Language>,
    /// Overwrite existing files.
    pub force: bool,
    /// Skip seeding `plans/invariants.json` into the state database.
    pub no_seed: bool,
    /// Skip skill scaffolding.
    pub minimal: bool,
    /// Skip creating/modifying `.gitignore`.
    pub no_gitignore: bool,
    /// Compute the plan without writing files or seeding the database.
    pub dry_run: bool,
}

/// Files written, skipped, or conflicted during an init run.
#[derive(Debug, Default, serde::Serialize)]
pub struct InitReport {
    /// Whether this run was a dry run (plan only, no side effects).
    pub dry_run: bool,
    /// Relative paths written.
    pub written: Vec<String>,
    /// Relative paths that already existed with identical content and were left untouched.
    pub skipped: Vec<String>,
    /// Relative paths that already existed with different content; reported so the
    /// adopter can review the divergence before deciding on `--force`.
    pub conflicts: Vec<String>,
    /// Invariants upserted into the state database.
    pub seeded: usize,
    /// Number of skills scaffolded (SKILL.md written).
    pub skills: usize,
    /// Resolved language pack.
    pub language: Language,
    /// Human-readable repository facts.
    pub detected: Vec<String>,
    /// Probed candidate signals for the resolved pack.
    pub candidates: Vec<Candidate>,
    /// Structured onboarding diagnostics (malformed manifests, unsupported
    /// Node commands, missing package managers/tools).
    pub diagnostics: Vec<diagnostic::InitDiagnostic>,
    /// Outcome of executing the generated contract once; filled by
    /// [`run_baseline`] (the CLI always runs it).
    pub baseline: Option<Baseline>,
}

const AGENTS_TEMPLATE: &str = include_str!("../templates/AGENTS.md");
const USE_RESTRICTIONS_TEMPLATE: &str = include_str!("../templates/USE_RESTRICTIONS.md");
const CONFIG_GENERIC: &str = include_str!("../templates/do-harness.toml.generic");
const CONFIG_WEB: &str = include_str!("../templates/do-harness.toml.web");
const INVARIANTS_RUST: &str = include_str!("../templates/plans/invariants.json.rust");
const INVARIANTS_GENERIC: &str = include_str!("../templates/plans/invariants.json.generic");
const RELEASING_RUNBOOK: &str = include_str!("../templates/plans/RELEASING.md");

pub(crate) const CHECK_RELEASE_PREFLIGHT: &str =
    include_str!("../templates/scripts/check-release-preflight.sh");

/// Scaffolds a harness workspace in `root`, then initializes the state
/// database and seeds the invariants.
///
/// The language pack is detected from repository reality unless
/// `opts.language` requests one explicitly. For Rust, the generated config
/// includes only the probes that passed; missing required tooling is
/// surfaced and omitted. Existing files are left untouched unless
/// `opts.force` is set; `.gitignore` is appended to rather than overwritten.
///
/// The baseline execution is a separate step ([`run_baseline`]) so callers
/// can scaffold without running the suite.
///
/// # Errors
///
/// Returns an error when a file cannot be written, the database cannot be
/// initialized, or `plans/invariants.json` does not match the decision-header
/// schema.
#[allow(clippy::too_many_lines)]
pub async fn init_workspace(root: &Path, opts: &InitOpts) -> Result<InitReport> {
    let existing_language = if root.join("do-harness.toml").exists() {
        crate::config::load(root, None)
            .await
            .ok()
            .and_then(|cfg| cfg.language)
    } else {
        None
    };
    let detection = detect::inspect(root, opts.language, existing_language.as_deref());
    let mut report = InitReport {
        dry_run: opts.dry_run,
        language: detection.language,
        detected: detection.findings,
        candidates: detection.candidates,
        diagnostics: detection.diagnostics,
        ..Default::default()
    };

    validate_existing_invariants(root, opts)?;

    let agents_contract = AGENTS_TEMPLATE.replace("{{VERSION}}", env!("CARGO_PKG_VERSION"));
    write_if_absent(
        root,
        "AGENTS.md",
        &agents_contract,
        opts.force,
        opts.dry_run,
        &mut report,
    )?;
    write_if_absent(
        root,
        "USE_RESTRICTIONS.md",
        USE_RESTRICTIONS_TEMPLATE,
        opts.force,
        opts.dry_run,
        &mut report,
    )?;
    let mut config = match report.language {
        Language::Rust => {
            let mut sensors = detect::included_specs(root, report.language, &report.candidates);
            // The generated pack always ships a real test gate: the wrapper
            // prefers nextest and falls back to `cargo test` with its own
            // zero-test guard, so a host without nextest still runs the suite
            // instead of losing the sensor entirely.
            for spec in &mut sensors {
                if spec.name == "test" {
                    spec.argv = vec!["bash".to_owned(), "scripts/check-test.sh".to_owned()];
                }
            }
            config_gen::generate_rust_config(&sensors)?
        }
        Language::Node => {
            let sensors = &detection.specs;
            node::generate_node_config(sensors)?
        }
        Language::Python => {
            let sensors = &detection.specs;
            python::generate_python_config(sensors)?
        }
        Language::Go => {
            let sensors = &detection.specs;
            go::generate_go_config(sensors)?
        }
        Language::Generic => CONFIG_GENERIC.to_owned(),
        Language::Web => CONFIG_WEB.to_owned(),
    };
    // The optional context-sanitization recipe is appended to every pack's
    // policy. It is commented out, so it changes no sensor and adds none to
    // any signal set; it documents the opt-in for an adopter who wants it.
    context_sanitization::append_config_hint(&mut config);
    write_if_absent(
        root,
        "do-harness.toml",
        &config,
        opts.force,
        opts.dry_run,
        &mut report,
    )?;
    let invariants = match report.language {
        Language::Rust => INVARIANTS_RUST,
        Language::Generic | Language::Web | Language::Node | Language::Python | Language::Go => {
            INVARIANTS_GENERIC
        }
    };
    write_if_absent(
        root,
        "plans/invariants.json",
        invariants,
        opts.force,
        opts.dry_run,
        &mut report,
    )?;
    scaffold_shared_scripts(root, opts, &mut report)?;
    // The optional context-sanitization check is language-agnostic and
    // independent of skill scaffolding, so it ships in every pack and under
    // `--minimal`. The sensor itself stays opt-in: the script is inert until
    // the adopter declares it and enables it.
    context_sanitization::scaffold(root, opts, &mut report)?;
    if report.language == Language::Rust {
        scaffold_scripts(root, opts, &mut report)?;
        // The runbook documents the release step the pack otherwise leaves to
        // each adopter to re-invent; it ships with the preflight it names.
        write_if_absent(
            root,
            "plans/RELEASING.md",
            RELEASING_RUNBOOK,
            opts.force,
            opts.dry_run,
            &mut report,
        )?;
        scaffold_crate(root, opts, &mut report)?;
    }
    if report.language == Language::Python {
        scaffold_python_scripts(root, opts, &mut report)?;
    }
    if report.language == Language::Go {
        scaffold_go_scripts(root, opts, &mut report)?;
    }
    if report.language == Language::Web {
        web::scaffold_web_scripts(root, opts, &mut report)?;
    }
    if !opts.minimal {
        skills::scaffold_skills(root, opts, &mut report)?;
    }
    if !opts.no_gitignore {
        gitignore::append_gitignore(
            root,
            report.language,
            opts.dry_run,
            &mut report.written,
            &mut report.skipped,
        )?;
    }
    if !opts.dry_run {
        // The metrics-event tree the scaffolded harness skill writes into; it is
        // ignored local state, so the directory is created rather than reported as
        // a scaffolded file.
        fs::create_dir_all(root.join(".agents/events")).with_context(|| {
            format!("failed to create {}", root.join(".agents/events").display())
        })?;

        if !opts.no_seed {
            report.seeded = seed_invariants(root, false).await?;
        }
    }
    Ok(report)
}

/// Runs the effective contract once and stores the outcome in `report`.
///
/// # Errors
///
/// Returns an error when the config cannot be loaded or executed.
pub async fn run_baseline(root: &Path, report: &mut InitReport) -> Result<()> {
    let (cfg, _) = crate::config::load_raw(root, None).await?;
    let omitted = config_gen::omitted_core_sensors(&report.candidates);
    report.baseline = Some(baseline::run(&cfg, root, &omitted)?);
    Ok(())
}

/// Validates a pre-existing `plans/invariants.json` BEFORE touching the
/// tree: a stale file would otherwise fail the seed step after ~20 files
/// have already been scaffolded.
fn validate_existing_invariants(root: &Path, opts: &InitOpts) -> Result<()> {
    if opts.force {
        return Ok(());
    }
    let path = root.join("plans/invariants.json");
    let Ok(existing) = fs::read_to_string(&path) else {
        return Ok(());
    };
    do_harness_types::parse_invariants_json(&existing).map(|_| ()).map_err(|e| {
        anyhow::anyhow!(
            "pre-existing {} does not match the DecisionHeader schema ({e}); fix or remove it before running init",
            path.display()
        )
    })?;
    Ok(())
}

/// Parses `plans/invariants.json` without touching the state database.
pub(crate) async fn load_invariants(root: &Path) -> Result<Vec<do_harness_types::DecisionHeader>> {
    let json_path = root.join("plans/invariants.json");
    let json = tokio::fs::read_to_string(&json_path)
        .await
        .with_context(|| format!("failed to read {}", json_path.display()))?;
    do_harness_types::parse_invariants_json(&json)
        .map_err(|e| anyhow::anyhow!("invalid plans/invariants.json: {e}"))
}

/// Upserts `plans/invariants.json` into the state database.
pub(crate) async fn seed_invariants(root: &Path, prune: bool) -> Result<usize> {
    let headers = load_invariants(root).await?;
    let conn = do_harness_db::connect_and_migrate(root).await?;
    Ok(do_harness_db::seed_invariants(&conn, &headers, prune).await?)
}

#[cfg(test)]
mod tests;
