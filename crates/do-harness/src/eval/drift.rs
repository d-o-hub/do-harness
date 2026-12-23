//! Read-only drift diagnostics for `do-harness eval --drift` (#885).
//!
//! Drift answers one question a behavior-changing PR raises: does the eval
//! suite still measure what it claims? It never grades a run, never invokes
//! `bless`, and never writes fixtures, baselines, or state: every finding is a
//! review signal the human triages with the classification policy in the
//! `eval-maintenance` skill. The command is idempotent by construction — two
//! consecutive runs read the same files and print the same report.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::report::Format;

/// One review signal for one skill.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(super) struct Finding {
    /// Stable machine-readable class, e.g. `duplicate_case_id`.
    code: &'static str,
    /// Case the finding indicts, when it is case-scoped.
    case: Option<i64>,
    /// Human-readable evidence for the reviewer.
    detail: String,
}

/// Findings for one skill, in report order.
#[derive(Debug, Default)]
pub(super) struct SkillDrift {
    /// Findings sorted by (code, case, detail) so output is deterministic.
    findings: Vec<Finding>,
}

/// Runs drift diagnostics over the discovered skills and prints the report.
///
/// Always returns `Ok`: drift findings are review signals, not gate failures —
/// a changed path alone must not fail a build, it must reach a reviewer.
///
/// # Errors
///
/// Returns an error only when a skill cannot be hashed or its baseline cannot
/// be read, i.e. when the diagnostics themselves are unreliable.
pub(super) async fn run_drift(
    root: &Path,
    entries: &[PathBuf],
    conn: &do_harness_db::Connection,
    format: Format,
) -> Result<()> {
    let mut skills = Vec::new();
    for entry in entries {
        let name = entry
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let drift = analyze_skill(root, entry, conn).await?;
        skills.push(SkillReport {
            skill: name,
            findings: drift.findings,
        });
    }
    let report = DriftReport { skills };
    if format == Format::Json {
        println!("{}", serde_json::to_string(&report)?);
    } else {
        for skill in &report.skills {
            for finding in &skill.findings {
                println!("{}: {}: {}", skill.skill, finding.code, finding.detail);
            }
        }
        let total: usize = report.skills.iter().map(|s| s.findings.len()).sum();
        println!(
            "drift: {} skill(s) inspected, {total} finding(s); review signals only, nothing was \
             rewritten, blessed, or deleted",
            report.skills.len()
        );
    }
    Ok(())
}

/// Serializable drift report: `--drift --format json` output shape.
#[derive(Debug, serde::Serialize)]
struct DriftReport {
    skills: Vec<SkillReport>,
}

/// Per-skill slice of the drift report.
#[derive(Debug, serde::Serialize)]
struct SkillReport {
    skill: String,
    findings: Vec<Finding>,
}

impl Finding {
    fn skill_scoped(code: &'static str, detail: String) -> Self {
        Self {
            code,
            case: None,
            detail,
        }
    }

    fn case_scoped(code: &'static str, case: i64, detail: String) -> Self {
        Self {
            code,
            case: Some(case),
            detail,
        }
    }
}

/// Collects every drift finding for one skill directory, read-only.
#[allow(clippy::too_many_lines)]
async fn analyze_skill(
    root: &Path,
    entry: &Path,
    conn: &do_harness_db::Connection,
) -> Result<SkillDrift> {
    let name = entry
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned();
    let mut findings = Vec::new();

    // Grader identity: the on-disk graders against the blessed baseline. This
    // is the one check the bless pipeline also enforces; drift reports it as a
    // review signal instead of failing the run.
    let hashes = crate::eval_integrity::grader_hashes(entry).await?;
    let baseline = do_harness_db::get_grader_baseline(conn, &name).await?;
    match &baseline {
        Some(baseline) if !hashes.matches_baseline(baseline) => {
            let changed = if hashes.walkthrough_sha == baseline.walkthrough_sha {
                "evals.json"
            } else {
                "walkthrough.sh"
            };
            findings.push(Finding::skill_scoped(
                "grader_identity_drift",
                format!(
                    "blessed grader identity no longer matches on-disk graders ({changed} \
                     changed); review the diff, then re-bless explicitly"
                ),
            ));
        }
        None => findings.push(Finding::skill_scoped(
            "unblessed_grader",
            "no blessed grader baseline recorded; grader identity is unverifiable until a \
             reviewed run is blessed"
                .to_owned(),
        )),
        Some(_) => {}
    }

    let evals = match super::grading::load_evals(entry).await {
        Ok(None) => {
            findings.push(Finding::skill_scoped(
                "no_evals",
                "skill ships no evals/evals.json; behavior changes cannot be detected".to_owned(),
            ));
            findings.sort();
            return Ok(SkillDrift { findings });
        }
        Ok(Some(evals)) => evals,
        Err(err) => {
            findings.push(Finding::skill_scoped(
                "invalid_fixture",
                format!("evals/evals.json does not parse: {err:#}"),
            ));
            findings.sort();
            return Ok(SkillDrift { findings });
        }
    };

    // Duplicate and missing case IDs: the suite's coverage map must be a set.
    let mut seen = BTreeSet::new();
    for case in &evals.evals {
        if !seen.insert(case.id) {
            findings.push(Finding::case_scoped(
                "duplicate_case_id",
                case.id,
                "case ID appears more than once; proposals cannot name a unique behavior"
                    .to_owned(),
            ));
        }
    }
    if let Some(max) = evals.evals.iter().map(|case| case.id).max() {
        let missing: Vec<String> = (1..=max)
            .filter(|id| !seen.contains(id))
            .map(|id| id.to_string())
            .collect();
        if !missing.is_empty() {
            findings.push(Finding::skill_scoped(
                "missing_case_id",
                format!(
                    "case ID(s) {} absent from the 1..={max} span",
                    missing.join(", ")
                ),
            ));
        }
    }

    for case in &evals.evals {
        // Ungraded assertions read like requirements but score nothing, so a
        // suite can look covered while measuring less than it claims.
        let ungraded: Vec<&str> = case
            .assertions
            .iter()
            .filter(|spec| !crate::eval_assert::is_graded(spec))
            .map(String::as_str)
            .collect();
        if !ungraded.is_empty() {
            findings.push(Finding::case_scoped(
                "ungraded_assertion",
                case.id,
                format!(
                    "{} ungraded assertion(s) score nothing: {}",
                    ungraded.len(),
                    ungraded.join("; ")
                ),
            ));
        }
        if case.assertions.iter().any(|spec| spec == "walk:")
            && !entry.join("evals/walkthrough.sh").is_file()
        {
            findings.push(Finding::case_scoped(
                "broken_grader_reference",
                case.id,
                "asserts walk: but evals/walkthrough.sh is absent".to_owned(),
            ));
        }
    }

    // Declared agent inputs that do not exist: `input_policy` would fail the
    // run; drift names them read-only so the reviewer sees the broken fixture.
    for input in &evals.agent_inputs {
        let cleaned = input.trim_end_matches(['/', '\\']);
        if !root.join(cleaned).exists() {
            findings.push(Finding::skill_scoped(
                "broken_fixture_reference",
                format!("agent_inputs entry '{input}' names no existing repository path"),
            ));
        }
    }

    // Uncovered mapped paths: a repository file the skill body points at that
    // no case mentions. A path changed by a PR with no case touching it is the
    // review signal for a missing example.
    for path in mapped_paths(root, &entry.join("SKILL.md"), &name) {
        let covered = evals.evals.iter().any(|case| {
            case.files.iter().any(|file| file == &path)
                || case
                    .assertions
                    .iter()
                    .chain(case.files.iter())
                    .chain([&case.prompt, &case.expected_output])
                    .any(|text| text.contains(&path))
        });
        if !covered {
            findings.push(Finding::skill_scoped(
                "uncovered_mapped_path",
                format!(
                    "SKILL.md maps repository path '{path}' but no eval case names it; a change \
                     to it lands unmeasured"
                ),
            ));
        }
    }

    findings.sort();
    Ok(SkillDrift { findings })
}

/// Repository-relative paths the SKILL.md body points at with backticks.
///
/// Only spans that name an existing file count: a `docs/foo.md` link in prose
/// that is really a URL or an example stays out. The skill's own tree is
/// excluded: SKILL.md referencing its own `references/` is layout, not a
/// mapped behavior.
fn mapped_paths(root: &Path, skill_md: &Path, skill_name: &str) -> Vec<String> {
    let Ok(body) = std::fs::read_to_string(skill_md) else {
        return Vec::new();
    };
    let own = format!(".agents/skills/{skill_name}/");
    let mut paths = BTreeSet::new();
    let mut rest = body.as_str();
    while let Some(open) = rest.find('`') {
        let Some(close_rel) = rest[open + 1..].find('`') else {
            break;
        };
        let span = &rest[open + 1..open + 1 + close_rel];
        rest = &rest[open + close_rel + 2..];
        let candidate = span.trim();
        let looks_like_path = !candidate.is_empty()
            && candidate.contains('/')
            && !candidate.contains("..")
            && !candidate.starts_with('/')
            && candidate
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-'))
            && std::path::Path::new(candidate).extension().is_some();
        if looks_like_path && !candidate.starts_with(&own) && root.join(candidate).is_file() {
            paths.insert(candidate.to_owned());
        }
    }
    paths.into_iter().collect()
}

#[cfg(test)]
#[path = "drift_tests.rs"]
mod tests;
