//! The `--plan` report: its versioned wire shape and its text rendering.
//!
//! One struct per reported concern keeps the JSON keys stable: a consumer reads
//! `selected` for what to run, `skipped`/`omissions` for why the rest is not
//! included, `unknowns` for inputs the plan could not read, and `fallback` for
//! whether the run is still bounded. Every vector is sorted before rendering,
//! so two runs over the same revisions are byte-identical.

use anyhow::Result;

use crate::report::Format;

use super::SHORT_SHA;

/// One selected skill and the evidence that selected it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct Selected {
    pub(super) skill: String,
    pub(super) reasons: Vec<String>,
    pub(super) paths: Vec<String>,
    pub(super) fixtures: Vec<String>,
}

/// One discovered skill the plan does not select.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct Skipped {
    pub(super) skill: String,
    pub(super) reason: String,
}

/// A changed path no mapping covers, with the classification that spared it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct Omission {
    pub(super) path: String,
    pub(super) reason: String,
}

/// An input the plan could not read, which always widens to the full suite.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct Unknown {
    pub(super) reason: String,
}

/// A requested revision and the commit it resolved to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct Revision {
    pub(super) requested: String,
    pub(super) sha: Option<String>,
}

/// Whether the plan still bounds the run.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct Fallback {
    pub(super) mode: &'static str,
    pub(super) reason: Option<String>,
}

/// The whole plan: deterministic, sorted, and stable across runs.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct PlanReport {
    pub(super) schema: u32,
    pub(super) status: &'static str,
    pub(super) base: Revision,
    pub(super) head: Revision,
    pub(super) comparison_point: &'static str,
    pub(super) merge_base: Option<String>,
    pub(super) changed_paths: Vec<String>,
    pub(super) unmapped: Vec<String>,
    pub(super) selected: Vec<Selected>,
    pub(super) skipped: Vec<Skipped>,
    pub(super) omissions: Vec<Omission>,
    pub(super) unknowns: Vec<Unknown>,
    pub(super) fallback: Fallback,
}
/// Prints the plan in the requested format.
pub(super) fn print_report(report: &PlanReport, format: Format) -> Result<()> {
    if format == Format::Json {
        println!("{}", serde_json::to_string(report)?);
        return Ok(());
    }
    println!(
        "plan: base {base} head {head} comparison {kind} {point}",
        base = describe(&report.base),
        head = describe(&report.head),
        kind = report.comparison_point,
        point = report
            .merge_base
            .as_deref()
            .map_or_else(|| "unresolved".to_owned(), short),
    );
    println!("changed: {} path(s)", report.changed_paths.len());
    for selected in &report.selected {
        let paths = if selected.paths.is_empty() {
            "—".to_owned()
        } else {
            selected.paths.join(", ")
        };
        println!(
            "select: {} (paths: {paths}; reasons: {})",
            selected.skill,
            selected.reasons.join("; ")
        );
    }
    for skipped in &report.skipped {
        println!("skip: {} ({})", skipped.skill, skipped.reason);
    }
    for path in &report.unmapped {
        println!("unmapped: {path} (no mapping covers it)");
    }
    for omission in &report.omissions {
        println!("omit: {} ({})", omission.path, omission.reason);
    }
    for unknown in &report.unknowns {
        println!("unknown: {}", unknown.reason);
    }
    if let Some(reason) = &report.fallback.reason {
        println!("fallback: full suite ({reason})");
    }
    println!(
        "plan: {} of {} skill(s) selected; planning only, run `do-harness eval` (optionally --skill <NAME>) to execute",
        report.selected.len(),
        report.selected.len() + report.skipped.len()
    );
    Ok(())
}

/// `requested (sha)` with the sha shortened for reading.
fn describe(revision: &Revision) -> String {
    match &revision.sha {
        Some(sha) => format!("{} ({})", revision.requested, short(sha)),
        None => format!("{} (unresolved)", revision.requested),
    }
}

/// The first [`SHORT_SHA`] characters of a resolved commit.
fn short(sha: &str) -> String {
    sha.chars().take(SHORT_SHA).collect()
}
