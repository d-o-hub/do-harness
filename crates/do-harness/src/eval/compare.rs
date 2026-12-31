//! Revision comparison for `do-harness eval compare` (#884, #895).
//!
//! Skill lift compares runs *with and without* guidance. A revision comparison
//! asks a different question: did the *same* behavior change between two
//! revisions? One lost case and one recovered case can leave the aggregate pass
//! rate unchanged while a real regression hides underneath.
//!
//! The comparison resolves both revisions to commits, creates clean isolated
//! snapshots via `git archive`, resolves skills in each snapshot by their
//! stable logical identity, and runs each skill's frozen case set in both
//! revisions. Verdicts are per case, so equal aggregate scores cannot hide a
//! regression, and a case that could not decide the task keeps its reason
//! instead of being scored as a pass. The caller's working tree is never
//! touched, no baseline is written, and the without-skill baseline never enters
//! the comparison.
//!
//! Missing, duplicate, contaminated, unsupported or interrupted pairs cannot
//! create a pass: a comparison that could not measure every case reports
//! INCONCLUSIVE rather than guessing. A confirmed regression is reported even
//! when other pairs are incomplete.

mod execute;
mod report;
mod snapshot;

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;

use crate::report::Format;

use self::execute::{CaseReading, Execution, FixtureError, inspect_skill, measure};
use self::report::{
    CaseTransition, CompareReport, PairVerdict, Revision, SkillComparison, print_report,
};

use super::CompareRequest;
use super::opts::RootSelection;
use super::resolution::{ResolvedSkill, resolve_skills_lenient};

fn usage_error(message: String) -> anyhow::Error {
    anyhow::Error::from(crate::exit::UsageError::msg(message))
}

/// Wire schema of the `--compare-revisions --format json` report.
///
/// Bumped to 2 when verdicts became measured observations: a case now carries
/// `unsupported`/`unexecuted`/`excluded` instead of a structural placeholder,
/// `base_passed`/`head_passed` are optional, and each skill reports the
/// digests of the case set each revision ran.
const COMPARE_SCHEMA: u32 = 2;

/// Executor that produced the verdicts in this report.
const EXECUTOR: &str = "deterministic";

/// Arm the comparison measures.
const ARM: &str = "with_skill";

/// Runs the revision comparison and prints the report.
///
/// # Errors
///
/// Returns a usage error when either revision cannot be resolved, a snapshot
/// cannot be created, no skills are discovered, or a revision's case set
/// cannot be executed as declared. A completed comparison always exits
/// success: a regression is a finding for a reviewer, not a gate.
pub(super) async fn run_compare(
    root: &Path,
    request: &CompareRequest<'_>,
    root_selection: RootSelection,
    skill: Option<&str>,
    format: Format,
) -> Result<()> {
    // Resolve both revisions to commits before creating any snapshot.
    let base_sha = snapshot::resolve_revision(root, request.base)?;
    let head_sha = snapshot::resolve_revision(root, request.head)?;

    let base_snapshot = snapshot::create_snapshot(root, &base_sha)?;
    let head_snapshot = snapshot::create_snapshot(root, &head_sha)?;
    let result = compare_snapshots(
        &Snapshot {
            path: base_snapshot.path(),
            sha: &base_sha,
            requested: request.base,
        },
        &Snapshot {
            path: head_snapshot.path(),
            sha: &head_sha,
            requested: request.head,
        },
        root_selection,
        skill,
    )
    .await;
    // Snapshots are always cleaned up, success or failure.
    let _ = base_snapshot.close();
    let _ = head_snapshot.close();
    let report = result?;
    print_report(&report, format)
}

/// One isolated revision snapshot under comparison.
struct Snapshot<'a> {
    path: &'a Path,
    sha: &'a str,
    /// Revision spelling the caller asked for, reported separately from the
    /// commit it resolved to.
    requested: &'a str,
}

impl Snapshot<'_> {
    /// Short revision label used in diagnostics.
    fn short(&self) -> String {
        self.sha.chars().take(12).collect()
    }
}

/// Resolves skills in both snapshots, pairs them by stable identity, and
/// compares their case sets case by case.
async fn compare_snapshots(
    base: &Snapshot<'_>,
    head: &Snapshot<'_>,
    root_selection: RootSelection,
    skill: Option<&str>,
) -> Result<CompareReport> {
    let base_skills = resolve_skills_lenient(base.path, root_selection, skill)?;
    // A directory alias belongs to the base checkout. Follow its logical
    // identity even if head renames the directory or reuses the old alias.
    if skill.is_some() && base_skills.len() > 1 {
        return Err(usage_error(
            "ambiguous --skill: directory and identity select different skills".into(),
        ));
    }
    let identity = skill
        .and_then(|_| base_skills.first())
        .map(|s| s.name.as_str());
    let mut head_skills = resolve_skills_lenient(head.path, root_selection, identity.or(skill))?;
    if let Some(name) = identity {
        head_skills.retain(|candidate| candidate.name == name);
    }

    if base_skills.is_empty() && head_skills.is_empty() {
        return Err(usage_error(format!(
            "no skills discovered in either revision ({} and {}): a comparison of zero skills is \
             not a pass",
            base.short(),
            head.short()
        )));
    }

    let mut report = CompareReport {
        schema: COMPARE_SCHEMA,
        status: "compared",
        verdict: "pass",
        executor: EXECUTOR,
        arm: ARM,
        base: Revision {
            requested: base.requested.to_owned(),
            sha: base.sha.to_owned(),
        },
        head: Revision {
            requested: head.requested.to_owned(),
            sha: head.sha.to_owned(),
        },
        skills: Vec::new(),
        transitions: Vec::new(),
        inconclusive_reasons: Vec::new(),
    };

    for base_skill in &base_skills {
        if let Some(head_skill) = head_skills.iter().find(|s| s.name == base_skill.name) {
            pair_skill(&mut report, base, base_skill, head, head_skill).await?;
        } else {
            report.inconclusive_reasons.push(format!(
                "skill '{}' exists in base {} but not in head {}: the pair is missing",
                base_skill.name,
                base.short(),
                head.short()
            ));
            report.skills.push(SkillComparison {
                name: base_skill.name.clone(),
                origin: base_skill.origin.as_str(),
                head_origin: None,
                paired: false,
                evidence: None,
                base_case_set_sha256: None,
                head_case_set_sha256: None,
                frozen_case_set: false,
                regressions: 0,
                improvements: 0,
            });
        }
    }
    // Skills that exist only in head are new; they have no base pair.
    for head_skill in &head_skills {
        if !base_skills.iter().any(|s| s.name == head_skill.name) {
            report.inconclusive_reasons.push(format!(
                "skill '{}' exists in head {} but not in base {}: no baseline to compare",
                head_skill.name,
                head.short(),
                base.short()
            ));
        }
    }

    if !report.inconclusive_reasons.is_empty() {
        report.status = "inconclusive";
    }
    report.verdict = if report.regressions() > 0 {
        "regression"
    } else if !report.inconclusive_reasons.is_empty() || report.transitions.is_empty() {
        "inconclusive"
    } else if report
        .transitions
        .iter()
        .any(|t| t.verdict == PairVerdict::UnchangedFailure)
    {
        "unchanged_failure"
    } else {
        "pass"
    };
    Ok(report)
}

/// Executes one paired skill in both revisions and records its transitions.
async fn pair_skill(
    report: &mut CompareReport,
    base: &Snapshot<'_>,
    base_skill: &ResolvedSkill,
    head: &Snapshot<'_>,
    head_skill: &ResolvedSkill,
) -> Result<()> {
    let mut base_exec = inspected(base, base_skill).await?;
    let mut head_exec = inspected(head, head_skill).await?;
    for (snapshot, execution) in [(base, &base_exec), (head, &head_exec)] {
        if execution.problem == Some(FixtureError::Absent) {
            report.inconclusive_reasons.push(format!(
                "skill '{}' ships no evals/evals.json at {}, so that revision has no frozen case \
                 set to run",
                base_skill.name,
                snapshot.short()
            ));
        }
    }

    let frozen_case_set = base_exec.case_set_sha == head_exec.case_set_sha
        && base_exec.walkthrough_sha == head_exec.walkthrough_sha;
    if !frozen_case_set {
        report.inconclusive_reasons.push(format!(
            "skill '{}' declares a different case set or walkthrough at {} and {}: \
             only base expectations are eligible",
            base_skill.name,
            base.short(),
            head.short()
        ));
    }
    if base_skill.origin != head_skill.origin {
        report.inconclusive_reasons.push(format!(
            "skill '{}' moved from a {} skill to a {} skill between revisions: the pairing \
             crosses two different skill layouts",
            base_skill.name,
            base_skill.origin.as_str(),
            head_skill.origin.as_str()
        ));
    }

    let measurable = base_skill.origin == head_skill.origin
        && base_exec.problem.is_none()
        && head_exec.problem.is_none();
    if measurable && !frozen_case_set && base_exec.subject_sha == head_exec.subject_sha {
        report.inconclusive_reasons.push(format!(
            "skill '{}': grader changed with unchanged guidance; missing retained trial evidence (executor status and assertion inputs) for replay",
            base_skill.name
        ));
    } else if measurable {
        measure(base.path, base_skill, base_skill, &mut base_exec).await?;
        measure(base.path, base_skill, head_skill, &mut head_exec).await?;
    }

    let transitions = pair_cases(report, &base_exec, &head_exec, base_skill, head_skill);
    let regressions = transitions
        .iter()
        .filter(|t| t.verdict == PairVerdict::Regression)
        .count();
    let improvements = transitions
        .iter()
        .filter(|t| t.verdict == PairVerdict::Improvement)
        .count();
    if transitions.is_empty() {
        report.inconclusive_reasons.push(format!(
            "skill '{}' produced no case pair to compare between {} and {}",
            base_skill.name,
            base.short(),
            head.short()
        ));
    }
    report.transitions.extend(transitions);
    report.skills.push(SkillComparison {
        name: base_skill.name.clone(),
        origin: base_skill.origin.as_str(),
        head_origin: Some(head_skill.origin.as_str()),
        paired: true,
        evidence: Some(report::Evidence {
            base_subject_sha256: base_exec.subject_sha,
            head_subject_sha256: head_exec.subject_sha,
            base_walkthrough_sha256: base_exec.walkthrough_sha,
            head_walkthrough_sha256: head_exec.walkthrough_sha,
            base_attempts: base_exec.attempts,
            head_attempts: head_exec.attempts,
        }),
        base_case_set_sha256: Some(base_exec.case_set_sha.clone()),
        head_case_set_sha256: Some(head_exec.case_set_sha.clone()),
        frozen_case_set,
        regressions,
        improvements,
    });
    Ok(())
}

/// Inspect the declared fixture without invoking revision code.
///
/// A fixture that does not parse, declares duplicate case ids or fails the
/// structure gate makes the revision unmeasurable, so the comparison fails with
/// that reason instead of publishing a partial verdict.
async fn inspected(snapshot: &Snapshot<'_>, skill: &ResolvedSkill) -> Result<Execution> {
    let execution = inspect_skill(skill).await?;
    match &execution.problem {
        Some(FixtureError::Invalid(reason)) => Err(usage_error(format!(
            "cannot compare skill '{}' at {}: {reason}",
            skill.name,
            snapshot.short()
        ))),
        Some(FixtureError::Absent) | None => Ok(execution),
    }
}

/// Pairs both revisions' cases by stable case id and reads each verdict.
fn pair_cases(
    report: &mut CompareReport,
    base_exec: &Execution,
    head_exec: &Execution,
    base_skill: &ResolvedSkill,
    head_skill: &ResolvedSkill,
) -> Vec<CaseTransition> {
    let head_cases: BTreeMap<i64, CaseReading> = head_exec
        .cases
        .iter()
        .map(|case| (case.id, *case))
        .collect();
    let mut transitions = Vec::new();

    for base_case in &base_exec.cases {
        match head_cases.get(&base_case.id) {
            Some(head_case) => transitions.push(CaseTransition {
                skill: base_skill.name.clone(),
                case_id: base_case.id,
                verdict: paired_verdict(report, base_case, head_case, base_skill, head_skill),
                base_passed: base_case.passed,
                head_passed: head_case.passed,
                base_unmeasured: base_case.unmeasured.map(execute::Unmeasured::as_str),
                head_unmeasured: head_case.unmeasured.map(execute::Unmeasured::as_str),
            }),
            None => transitions.push(CaseTransition {
                skill: base_skill.name.clone(),
                case_id: base_case.id,
                verdict: PairVerdict::MissingInHead,
                base_passed: base_case.passed,
                head_passed: None,
                base_unmeasured: base_case.unmeasured.map(execute::Unmeasured::as_str),
                head_unmeasured: None,
            }),
        }
    }
    // Cases that exist only in head have no base pair.
    for head_case in &head_exec.cases {
        if !base_exec.cases.iter().any(|case| case.id == head_case.id) {
            transitions.push(CaseTransition {
                skill: head_skill.name.clone(),
                case_id: head_case.id,
                verdict: PairVerdict::MissingInBase,
                base_passed: None,
                head_passed: head_case.passed,
                base_unmeasured: None,
                head_unmeasured: head_case.unmeasured.map(execute::Unmeasured::as_str),
            });
        }
    }
    transitions
}

/// Reads one paired case's verdict, recording why an unmeasured side is not a
/// pass.
fn paired_verdict(
    report: &mut CompareReport,
    base_case: &CaseReading,
    head_case: &CaseReading,
    base_skill: &ResolvedSkill,
    head_skill: &ResolvedSkill,
) -> PairVerdict {
    match (base_case.passed, head_case.passed) {
        (Some(true), Some(false)) => PairVerdict::Regression,
        (Some(false), Some(true)) => PairVerdict::Improvement,
        (Some(true), Some(true)) => PairVerdict::UnchangedPass,
        (Some(false), Some(false)) => PairVerdict::UnchangedFailure,
        _ => {
            let unmeasured = base_case
                .unmeasured
                .or(head_case.unmeasured)
                .unwrap_or(execute::Unmeasured::Unsupported);
            let side = if base_case.passed.is_none() {
                ("base", base_skill)
            } else {
                ("head", head_skill)
            };
            report.inconclusive_reasons.push(format!(
                "case {} of skill '{}' was not measured at {} ({}): an unmeasured pair is not a \
                 pass",
                base_case.id,
                side.1.name,
                side.0,
                unmeasured.as_str()
            ));
            match unmeasured {
                execute::Unmeasured::Unexecuted => PairVerdict::Unexecuted,
                execute::Unmeasured::Excluded => PairVerdict::Excluded,
                execute::Unmeasured::Unsupported => PairVerdict::Unsupported,
            }
        }
    }
}
