//! Read-only eval planning for `do-harness eval --plan` (#883).
//!
//! The planner answers *which evals a committed change affects* without running
//! one: it resolves the requested revisions to commits, diffs the merge base to
//! the head, and matches the changed paths against the `[eval-plan]` table. It
//! never executes a case, never writes evidence or a database row, and never
//! calls a model; a separate invocation does the work the plan selects.
//!
//! Every uncertain input widens coverage instead of narrowing it. An unmapped
//! executable change, a removed mapping, a base revision that cannot be read or
//! parsed, and a shallow checkout that cannot resolve the base all produce the
//! full suite: the report is a selection aid, so the safe failure is running
//! everything, never running nothing.

use std::path::Path;

use anyhow::{Result, bail};

use crate::config::EvalPlanConfig;
use crate::report::Format;

use super::PlanRequest;

mod report;
mod select;

use report::{Fallback, PlanReport, Revision, Selected, Skipped, Unknown, print_report};
use select::{changed_paths, compile, select, selected_entries, unmapped_reason};

/// Wire schema of the `--plan --format json` report.
const PLAN_SCHEMA: u32 = 1;
/// Report width of a resolved commit in text output.
const SHORT_SHA: usize = 7;
/// Paths quoted in one fallback reason, so a wide change set stays bounded.
const FALLBACK_PATHS: usize = 5;

/// The comparison point every plan uses: the merge base of the two revisions.
const COMPARISON_MERGE_BASE: &str = "merge-base";
/// The configuration file the plan reads its mappings from.
const POLICY_FILE: &str = "do-harness.toml";

/// Plans the eval selection for one revision pair and prints it.
///
/// # Errors
///
/// Returns a usage error when the configuration is invalid, names a skill that
/// does not exist, or when skill discovery fails: those are operator problems
/// the plan cannot report around.
pub(super) async fn run_plan(root: &Path, request: &PlanRequest<'_>, format: Format) -> Result<()> {
    let config = crate::config::load(root, request.config)
        .await
        .map_err(crate::exit::UsageError::wrap)?;
    let skills = discovered_skills(root)?;
    validate_targets(&config.eval_plan, &skills)?;
    let report = plan(root, request.base, request.head, &config.eval_plan, &skills);
    print_report(&report, format)
}

/// Skill directory names under `.agents/skills`, sorted; empty when the
/// directory is absent.
fn discovered_skills(root: &Path) -> Result<Vec<String>> {
    let skills_root = root.join(".agents/skills");
    if !skills_root.is_dir() {
        return Ok(Vec::new());
    }
    let entries = super::orchestrator::discover_skills(&skills_root)?;
    Ok(entries
        .iter()
        .filter_map(|entry| entry.file_name().and_then(|name| name.to_str()))
        .map(str::to_owned)
        .collect())
}

/// Rejects a mapping that names a skill the repository does not ship.
fn validate_targets(config: &EvalPlanConfig, skills: &[String]) -> Result<()> {
    for mapping in &config.mappings {
        for skill in &mapping.skills {
            if skills.iter().any(|known| known == skill) {
                continue;
            }
            let declared = if skills.is_empty() {
                "no skill was discovered under .agents/skills".to_owned()
            } else {
                format!("declared skills: {}", skills.join(", "))
            };
            bail!(
                "[eval-plan] mapping '{}' names skill '{skill}' but .agents/skills/{skill}/SKILL.md is missing ({declared})",
                mapping.id
            );
        }
    }
    Ok(())
}

/// Builds the plan for one revision pair.
///
/// Always returns a report: an unreadable revision, base policy or diff is an
/// `unknown` that widens to the full suite, never an empty selection.
fn plan(
    root: &Path,
    base: &str,
    head: &str,
    config: &EvalPlanConfig,
    skills: &[String],
) -> PlanReport {
    let mut report = PlanReport {
        schema: PLAN_SCHEMA,
        status: "selected",
        base: Revision {
            requested: base.to_owned(),
            sha: None,
        },
        head: Revision {
            requested: head.to_owned(),
            sha: None,
        },
        comparison_point: COMPARISON_MERGE_BASE,
        merge_base: None,
        changed_paths: Vec::new(),
        unmapped: Vec::new(),
        selected: Vec::new(),
        skipped: Vec::new(),
        omissions: Vec::new(),
        unknowns: Vec::new(),
        fallback: Fallback {
            mode: "none",
            reason: None,
        },
    };
    let (changed, comparison) = match crate::changes::compare_range(root, base, head) {
        Ok(resolved) => resolved,
        Err(error) => {
            report.unknowns.push(Unknown {
                reason: format!(
                    "cannot compare '{base}' with '{head}': {error}; the plan cannot bound the run, so every discovered eval is selected"
                ),
            });
            return widen(report, skills);
        }
    };
    report.base.sha = Some(comparison.base.clone());
    report.head.sha = Some(comparison.head.clone());
    report.merge_base = Some(comparison.merge_base.clone());

    let (base_config, base_unknown) = base_policy(root, &comparison.merge_base);
    if let Some(unknown) = base_unknown {
        report.unknowns.push(Unknown { reason: unknown });
        return widen(report, skills);
    }
    report.changed_paths = changed_paths(&changed);
    let compiled = compile(config, base_config.as_ref());
    let (selection, unmapped) = select(&compiled, &report.changed_paths, skills);
    report.omissions = unmapped.omissions;
    if !unmapped.paths.is_empty() {
        report.unmapped = unmapped.paths;
        return widen(report, skills);
    }
    report.selected = selected_entries(selection);
    report.skipped = skills
        .iter()
        .filter(|skill| {
            !report
                .selected
                .iter()
                .any(|selected| selected.skill == **skill)
        })
        .map(|skill| Skipped {
            skill: skill.clone(),
            reason: "no mapped path matched".to_owned(),
        })
        .collect();
    report
}

/// Reads and validates the base revision's `[eval-plan]` table from git.
fn base_policy(root: &Path, sha: &str) -> (Option<EvalPlanConfig>, Option<String>) {
    let spec = format!("{sha}:do-harness.toml");
    let exists = crate::changes::git_command(root)
        .args(["cat-file", "-e", spec.as_str()])
        .output();
    match exists {
        Ok(output) if output.status.success() => {}
        // A base revision without a config file is a repository that never
        // declared a plan; it contributes no mappings rather than an unknown.
        Ok(_) => return (None, None),
        Err(error) => {
            return (
                None,
                Some(format!(
                    "cannot read the base policy '{spec}': {error}; the base table's coverage is unknown"
                )),
            );
        }
    }
    let shown = crate::changes::git_command(root)
        .args(["show", spec.as_str()])
        .output();
    let text = match shown {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).into_owned()
        }
        Ok(output) => {
            return (
                None,
                Some(format!(
                    "cannot read the base policy '{spec}': {}; the base table's coverage is unknown",
                    String::from_utf8_lossy(&output.stderr).trim()
                )),
            );
        }
        Err(error) => {
            return (
                None,
                Some(format!(
                    "cannot read the base policy '{spec}': {error}; the base table's coverage is unknown"
                )),
            );
        }
    };
    match crate::config::parse_str(&text) {
        Ok(config) => (Some(config.eval_plan), None),
        Err(error) => (
            None,
            Some(format!(
                "cannot parse the base policy '{spec}' ({error}); the base table's coverage is unknown"
            )),
        ),
    }
}

/// Replaces the selection with the full suite for the reason the plan recorded.
fn widen(mut report: PlanReport, skills: &[String]) -> PlanReport {
    let reason = report
        .unknowns
        .first()
        .map(|unknown| unknown.reason.clone())
        .or_else(|| (!report.unmapped.is_empty()).then(|| unmapped_reason(&report.unmapped)))
        .unwrap_or_else(|| "the plan could not bound the run".to_owned());
    report.selected = skills
        .iter()
        .map(|skill| Selected {
            skill: skill.clone(),
            reasons: vec![format!("full-suite fallback: {reason}")],
            paths: Vec::new(),
            fixtures: Vec::new(),
        })
        .collect();
    report.skipped.clear();
    report.fallback = Fallback {
        mode: "full-suite",
        reason: Some(reason),
    };
    report.status = if report.unknowns.is_empty() {
        "full-suite"
    } else {
        "incomplete"
    };
    report
}
#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
