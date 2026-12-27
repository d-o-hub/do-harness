//! Wire shape and text rendering for `do-harness eval compare` (#884).
//!
//! The JSON report is the durable surface: one entry per skill with its pairing
//! status, one entry per case transition with its verdict, and an explicit list
//! of reasons the comparison is inconclusive. `status` is `compared` only when
//! every case paired cleanly; anything less reads `inconclusive` so a partial
//! comparison can never be mistaken for a pass.

use anyhow::Result;

use crate::report::Format;

/// Verdict of one paired case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum PairVerdict {
    /// Passed at base, failed at head: a confirmed regression.
    Regression,
    /// Failed at base, passed at head: a confirmed improvement.
    Improvement,
    /// Passed at both revisions.
    UnchangedPass,
    /// Failed at both revisions: a pre-existing, unresolved defect.
    UnchangedFailure,
    /// The case exists at base but not at head.
    MissingInHead,
    /// The case exists at head but not at base.
    MissingInBase,
}

impl PairVerdict {
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Regression => "regression",
            Self::Improvement => "improvement",
            Self::UnchangedPass => "unchanged_pass",
            Self::UnchangedFailure => "unchanged_failure",
            Self::MissingInHead => "missing_in_head",
            Self::MissingInBase => "missing_in_base",
        }
    }
}

/// One resolved revision in the comparison.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct Revision {
    pub(super) requested: String,
    pub(super) sha: String,
}

/// How one skill paired across the two revisions.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct SkillComparison {
    pub(super) name: String,
    pub(super) origin: &'static str,
    pub(super) paired: bool,
    pub(super) regressions: usize,
    pub(super) improvements: usize,
}

/// One case's transition between the two revisions.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct CaseTransition {
    pub(super) skill: String,
    pub(super) case_id: i64,
    pub(super) verdict: PairVerdict,
    pub(super) base_passed: bool,
    pub(super) head_passed: bool,
}

/// The whole comparison report.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct CompareReport {
    pub(super) schema: u32,
    pub(super) status: &'static str,
    pub(super) base: Revision,
    pub(super) head: Revision,
    pub(super) skills: Vec<SkillComparison>,
    pub(super) transitions: Vec<CaseTransition>,
    pub(super) inconclusive_reasons: Vec<String>,
}

/// Prints the report in the requested format.
pub(super) fn print_report(report: &CompareReport, format: Format) -> Result<()> {
    if format == Format::Json {
        println!("{}", serde_json::to_string(report)?);
        return Ok(());
    }
    println!(
        "compare {} -> {}",
        short_sha(&report.base.sha),
        short_sha(&report.head.sha)
    );
    for skill in &report.skills {
        let pairing = if skill.paired { "paired" } else { "UNPAIRED" };
        println!(
            "skill {} ({}): {} regressions={} improvements={}",
            skill.name, skill.origin, pairing, skill.regressions, skill.improvements
        );
    }
    for transition in &report.transitions {
        println!(
            "case {} {}: {} (base={} head={})",
            transition.skill,
            transition.case_id,
            transition.verdict.as_str(),
            transition.base_passed,
            transition.head_passed
        );
    }
    for reason in &report.inconclusive_reasons {
        println!("inconclusive: {reason}");
    }
    println!("compare: {}", report.status);
    Ok(())
}

/// First 7 characters of a commit SHA for text output.
fn short_sha(sha: &str) -> String {
    sha.chars().take(7).collect()
}
