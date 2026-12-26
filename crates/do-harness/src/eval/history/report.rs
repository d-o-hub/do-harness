//! Wire shape and text rendering for `do-harness eval --history` (#878).
//!
//! The JSON report is the durable surface: one `runs` entry per recorded run
//! with its identity digest, one `pairs` entry per comparable pair with its
//! verdict and delta, and one `excluded` entry per pair the comparison could
//! not use, with the reason and the changed identity fields. `counts` keeps
//! coverage visible, so a report that compared nothing cannot read as a pass.

use anyhow::Result;

use crate::report::Format;

/// Rendered width of a digest in text output.
const SHORT_DIGEST: usize = 12;

/// Verdict of one comparable pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Verdict {
    /// The candidate moved up by more than the tolerance.
    Improvement,
    /// The candidate moved down by more than the tolerance.
    Regression,
    /// The candidate moved inside the tolerance.
    NoChange,
}

impl Verdict {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Improvement => "improvement",
            Self::Regression => "regression",
            Self::NoChange => "no_change",
        }
    }
}

/// Why a pair could not be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Exclusion {
    /// The run predates identities, or its identity failed to persist.
    IdentityMissing,
    /// No earlier run of the same skill and mode exists.
    NoBaseline,
    /// The two identities differ: the runs measured different conditions.
    IdentityChanged,
    /// More than one earlier run shares the candidate's identity.
    AmbiguousBaseline,
    /// The identity was written under a schema this binary does not compare.
    UnsupportedIdentityVersion,
    /// Nothing graded, or too few trials to support a recommendation.
    InsufficientEvidence,
}

impl Exclusion {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::IdentityMissing => "identity_missing",
            Self::NoBaseline => "no_baseline",
            Self::IdentityChanged => "identity_changed",
            Self::AmbiguousBaseline => "ambiguous_baseline",
            Self::UnsupportedIdentityVersion => "unsupported_identity_version",
            Self::InsufficientEvidence => "insufficient_evidence",
        }
    }
}

/// One recorded run as the history reports it.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct RunEntry {
    pub(super) id: i64,
    pub(super) skill: String,
    pub(super) mode: &'static str,
    pub(super) pass_rate: Option<f64>,
    pub(super) graded: i64,
    pub(super) passed: i64,
    pub(super) without_pass_rate: Option<f64>,
    pub(super) ran_at: i64,
    pub(super) identity_version: Option<u32>,
    pub(super) identity_digest: Option<String>,
    pub(super) subject_digest: Option<String>,
}

impl RunEntry {
    pub(super) fn from_view(view: &super::RunView<'_>) -> Self {
        let run = view.run;
        Self {
            id: run.id,
            skill: run.skill_name.clone(),
            mode: run.mode.as_str(),
            pass_rate: run.pass_rate,
            graded: run.graded,
            passed: run.passed,
            without_pass_rate: run.without_pass_rate,
            ran_at: run.ran_at,
            identity_version: view.version(),
            identity_digest: view.digest().map(str::to_owned),
            subject_digest: view.subject().map(str::to_owned),
        }
    }
}

/// One comparable pair and its verdict.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct PairEntry {
    pub(super) skill: String,
    pub(super) mode: &'static str,
    pub(super) baseline_id: i64,
    pub(super) candidate_id: i64,
    pub(super) baseline_pass_rate: f64,
    pub(super) candidate_pass_rate: f64,
    pub(super) delta: f64,
    pub(super) tolerance: f64,
    pub(super) verdict: Verdict,
    pub(super) subject_changed: bool,
}

/// One pair the comparison could not use, with the reason.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct Excluded {
    pub(super) skill: String,
    pub(super) mode: &'static str,
    pub(super) candidate_id: i64,
    pub(super) reason: Exclusion,
    pub(super) detail: String,
}

/// Coverage tally: how much of the history the verdicts actually cover.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub(super) struct Counts {
    pub(super) runs: usize,
    pub(super) pairs: usize,
    pub(super) excluded: usize,
    pub(super) verdicts: std::collections::BTreeMap<&'static str, usize>,
    pub(super) exclusions: std::collections::BTreeMap<&'static str, usize>,
}

/// The whole report: deterministic, sorted, and stable across runs.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct HistoryReport {
    pub(super) schema: u32,
    pub(super) status: &'static str,
    pub(super) counts: Counts,
    pub(super) runs: Vec<RunEntry>,
    pub(super) pairs: Vec<PairEntry>,
    pub(super) excluded: Vec<Excluded>,
}

/// Prints the report in the requested format.
pub(super) fn print_report(report: &HistoryReport, format: Format) -> Result<()> {
    if format == Format::Json {
        println!("{}", serde_json::to_string(report)?);
        return Ok(());
    }
    for run in &report.runs {
        println!(
            "run {id} {skill} {mode} pass={pass} graded={graded} passed={passed} subject={subject} identity={identity}",
            id = run.id,
            skill = run.skill,
            mode = run.mode,
            pass = rate(run.pass_rate),
            graded = run.graded,
            passed = run.passed,
            subject = run
                .subject_digest
                .as_deref()
                .map_or_else(|| "missing".to_owned(), short),
            identity = match (&run.identity_version, &run.identity_digest) {
                (Some(version), Some(digest)) => format!("v{version}:{}", short(digest)),
                _ => "missing".to_owned(),
            },
        );
    }
    for pair in &report.pairs {
        println!(
            "pair {skill} {mode} {baseline} -> {candidate}: {verdict} ({delta:+.2} against tolerance {tolerance:.2}, guidance {subject})",
            skill = pair.skill,
            mode = pair.mode,
            baseline = pair.baseline_id,
            candidate = pair.candidate_id,
            verdict = pair.verdict.as_str(),
            delta = pair.delta,
            tolerance = pair.tolerance,
            subject = if pair.subject_changed {
                "changed"
            } else {
                "unchanged"
            },
        );
    }
    for entry in &report.excluded {
        println!(
            "excluded {skill} {mode} (candidate {candidate}): {reason} ({detail})",
            skill = entry.skill,
            mode = entry.mode,
            candidate = entry.candidate_id,
            reason = entry.reason.as_str(),
            detail = entry.detail,
        );
    }
    println!(
        "history: {} run(s), {} pair(s) compared, {} excluded{}",
        report.counts.runs,
        report.counts.pairs,
        report.counts.excluded,
        tally(&report.counts),
    );
    Ok(())
}

/// `label=count` summary of the exclusion reasons, when there are any.
fn tally(counts: &Counts) -> String {
    if counts.exclusions.is_empty() {
        return String::new();
    }
    format!(
        " ({})",
        counts
            .exclusions
            .iter()
            .map(|(reason, count)| format!("{reason}={count}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// A pass rate as text, with `n/a` for a run that graded nothing.
fn rate(value: Option<f64>) -> String {
    value.map_or_else(|| "n/a".to_owned(), |rate| format!("{rate:.2}"))
}

/// The first [`SHORT_DIGEST`] characters of a digest.
fn short(digest: &str) -> String {
    digest.chars().take(SHORT_DIGEST).collect()
}
