//! Wire shape and text rendering for `do-harness eval compare` (#884, #895).
//!
//! The JSON report is the durable surface: one entry per skill with its
//! pairing status and the digests of the case set each revision ran, one entry
//! per case transition with its measured verdict or the reason it carries
//! none, and an explicit list of reasons the comparison is inconclusive.
//! `status` is `compared` only when every case paired as a measured
//! observation under the same case set; anything less reads `inconclusive` so
//! a partial comparison can never be mistaken for a pass.
//!
//! Provenance is part of the contract, not decoration: `executor` and `arm`
//! state what produced the verdicts, and each skill carries the case-set and
//! walkthrough digests of both revisions so a reader can prove the two sides
//! ran the same frozen cases and that only the subject changed.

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
    /// Failed at both revisions: a pre-existing, unresolved defect, reported
    /// without attributing it to the change under review.
    UnchangedFailure,
    /// The case exists at base but not at head.
    MissingInHead,
    /// The case exists at head but not at base.
    MissingInBase,
    /// The case grades no required assertion, so nothing decides the task.
    Unsupported,
    /// The executor reported no known status: neither a pass nor a failure.
    Unexecuted,
    /// The trial was excluded, so it is not an observation of the task.
    Excluded,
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
            Self::Unsupported => "unsupported",
            Self::Unexecuted => "unexecuted",
            Self::Excluded => "excluded",
        }
    }
}

/// One resolved revision in the comparison.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct Revision {
    pub(super) requested: String,
    pub(super) sha: String,
}

/// Snapshot provenance. Only the base walkthrough is eligible to execute.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct Evidence {
    pub(super) base_subject_sha256: String,
    pub(super) head_subject_sha256: String,
    pub(super) base_walkthrough_sha256: String,
    pub(super) head_walkthrough_sha256: String,
    pub(super) base_attempts: usize,
    pub(super) head_attempts: usize,
}

/// How one skill paired across the two revisions.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct SkillComparison {
    pub(super) name: String,
    pub(super) origin: &'static str,
    /// Origin of the head-side skill; `None` when the pair is missing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) head_origin: Option<&'static str>,
    pub(super) paired: bool,
    #[serde(flatten)]
    pub(super) evidence: Option<Evidence>,
    /// Digest of the case set declared at base; `None` when the skill exists
    /// in the other revision only and nothing was executed here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) base_case_set_sha256: Option<String>,
    /// Digest of the case set declared at head; `None` when no head-side skill
    /// was paired with this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) head_case_set_sha256: Option<String>,
    /// Whether both revisions declare byte-identical case sets and walkthroughs.
    pub(super) frozen_case_set: bool,
    pub(super) regressions: usize,
    pub(super) improvements: usize,
}

/// One case's transition between the two revisions.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct CaseTransition {
    pub(super) skill: String,
    pub(super) case_id: i64,
    pub(super) verdict: PairVerdict,
    /// Measured verdict at base; `None` when the case was not measured there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) base_passed: Option<bool>,
    /// Measured verdict at head; `None` when the case was not measured there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) head_passed: Option<bool>,
    /// Why the base case carries no verdict, when it does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) base_unmeasured: Option<&'static str>,
    /// Why the head case carries no verdict, when it does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) head_unmeasured: Option<&'static str>,
}

/// The whole comparison report.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct CompareReport {
    pub(super) schema: u32,
    pub(super) verdict: &'static str,
    pub(super) status: &'static str,
    /// Executor selected for eligible pairs.
    pub(super) executor: &'static str,
    /// Arm the comparison measures. A revision comparison answers what the
    /// subject does *with* its guidance, so the without-skill baseline never
    /// enters it.
    pub(super) arm: &'static str,
    pub(super) base: Revision,
    pub(super) head: Revision,
    pub(super) skills: Vec<SkillComparison>,
    pub(super) transitions: Vec<CaseTransition>,
    pub(super) inconclusive_reasons: Vec<String>,
}

impl CompareReport {
    /// Confirmed regressions across every schema-level pair.
    #[must_use]
    pub(super) fn regressions(&self) -> usize {
        self.transitions
            .iter()
            .filter(|transition| transition.verdict == PairVerdict::Regression)
            .count()
    }
}

/// Prints the report in the requested format.
pub(super) fn print_report(report: &CompareReport, format: Format) -> Result<()> {
    if format == Format::Json {
        println!("{}", serde_json::to_string(report)?);
        return Ok(());
    }
    println!(
        "compare {} -> {} ({} arm={})",
        report.base.sha, report.head.sha, report.executor, report.arm
    );
    for skill in &report.skills {
        let pairing = if skill.paired { "paired" } else { "UNPAIRED" };
        let frozen = if skill.frozen_case_set {
            "frozen"
        } else {
            "CHANGED-CASE-SET"
        };
        println!(
            "skill {} ({}): {} {} regressions={} improvements={}",
            skill.name, skill.origin, pairing, frozen, skill.regressions, skill.improvements
        );
    }
    for transition in &report.transitions {
        let base = measured(transition.base_passed, transition.base_unmeasured);
        let head = measured(transition.head_passed, transition.head_unmeasured);
        println!(
            "case {} {}: {} (base={base} head={head})",
            transition.skill,
            transition.case_id,
            transition.verdict.as_str(),
        );
    }
    for reason in &report.inconclusive_reasons {
        println!("inconclusive: {reason}");
    }
    // A confirmed regression is reported even when other pairs are
    // incomplete, so the count never hides behind an inconclusive status.
    println!(
        "compare: {} regressions={} improvements={} verdict={}",
        report.status,
        report.regressions(),
        report
            .transitions
            .iter()
            .filter(|transition| transition.verdict == PairVerdict::Improvement)
            .count(),
        report.verdict
    );
    Ok(())
}

/// Text rendering of one side of a case pair.
fn measured(passed: Option<bool>, unmeasured: Option<&'static str>) -> String {
    match (passed, unmeasured) {
        (Some(passed), _) => passed.to_string(),
        (None, Some(reason)) => reason.to_owned(),
        (None, None) => "missing".to_owned(),
    }
}
