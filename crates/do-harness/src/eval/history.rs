//! Read-only eval history and baseline/candidate comparison (#878).
//!
//! `do-harness eval --history` lists the runs the harness recorded, and
//! `--compare` pairs each skill's newest run with the newest earlier run
//! recorded under the *same* comparison identity, then verdicts the change.
//! Nothing here runs an eval, writes a row, or blesses anything: a comparison
//! is evidence a reviewer reads, never a gate that lets a flaky run fail CI.
//!
//! A pair is only eligible when its two identities agree. Every other outcome is
//! an exclusion with a reason — a run recorded before identities existed, a
//! changed grader or executor, an ambiguous baseline, a contaminated baseline,
//! or too few observations — because a missing identity cannot establish
//! equivalence and a low sample count cannot support a recommendation.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use do_harness_db::{EvalRunIdentity, RecordedRun};
use do_harness_types::{EvalMode, SkillEvalRun};

use crate::report::Format;

use super::HistoryRequest;
use super::identity::IDENTITY_VERSION;

mod report;

use report::{
    Counts, Excluded, Exclusion, HistoryReport, PairEntry, RunEntry, Verdict, print_report,
};

/// Wire schema of the `--history --format json` report.
const HISTORY_SCHEMA: u32 = 1;
/// Identity fields named in one `identity_changed` exclusion.
const NAMED_FIELDS: usize = 8;
/// Agent-mode trials below this count are not a sample (#807 pairing).
const MIN_AGENT_TRIALS: u64 = 2;

/// One recorded run with its identity parsed once.
struct RunView<'a> {
    run: &'a SkillEvalRun,
    record: Option<&'a EvalRunIdentity>,
    identity: Option<serde_json::Value>,
}

impl<'a> RunView<'a> {
    fn new(recorded: &'a RecordedRun) -> Self {
        let record = recorded.identity.as_ref();
        let identity = record
            .and_then(|identity| serde_json::from_str::<serde_json::Value>(&identity.json).ok());
        Self {
            run: &recorded.run,
            record,
            identity,
        }
    }

    fn digest(&self) -> Option<&str> {
        self.record.map(|identity| identity.digest.as_str())
    }

    fn subject(&self) -> Option<&str> {
        self.record
            .and_then(|identity| identity.subject_digest.as_deref())
    }

    fn version(&self) -> Option<u32> {
        self.record.map(|identity| identity.version)
    }

    /// One nested identity value, e.g. `protocol.trials`.
    fn field(&self, path: &[&str]) -> Option<&serde_json::Value> {
        let mut current = self.identity.as_ref()?;
        for key in path {
            current = current.get(key)?;
        }
        Some(current)
    }

    fn digit(&self, path: &[&str]) -> Option<u64> {
        self.field(path).and_then(serde_json::Value::as_u64)
    }

    fn text(&self, path: &[&str]) -> Option<&str> {
        self.field(path).and_then(serde_json::Value::as_str)
    }
}

/// Prints the eval history (and, with `--compare`, the paired verdicts).
///
/// # Errors
///
/// Returns an error when the state database cannot be read. A report that can
/// be produced always exits success: a regression is a finding for a reviewer,
/// and a comparison is not a gate.
pub(super) async fn run_history(
    root: &Path,
    skill: Option<&str>,
    request: &HistoryRequest,
    format: Format,
) -> Result<()> {
    let conn = do_harness_db::connect_and_migrate(root)
        .await
        .map_err(crate::exit::UsageError::wrap)?;
    let names = if let Some(name) = skill {
        vec![name.to_owned()]
    } else {
        let mut names: Vec<String> = do_harness_db::list_all_skill_evals(&conn)
            .await?
            .into_iter()
            .map(|eval| eval.skill_name)
            .collect();
        names.sort();
        names.dedup();
        names
    };
    let mut runs = Vec::new();
    for name in &names {
        let mut listed =
            do_harness_db::list_recorded_runs_page(&conn, name, Some(request.limit), 0).await?;
        listed.reverse();
        runs.extend(listed);
    }
    let report = build_report(&runs, request.compare);
    print_report(&report, format)?;
    Ok(())
}

/// Builds the report from the recorded rows, newest run per skill first.
fn build_report(runs: &[RecordedRun], compare: bool) -> HistoryReport {
    let views: Vec<RunView<'_>> = runs.iter().map(RunView::new).collect();
    let mut counts = Counts {
        runs: views.len(),
        ..Counts::default()
    };
    let mut pairs = Vec::new();
    let mut excluded = Vec::new();
    if compare {
        for (key, group) in groups(&views) {
            match compare_group(&key, &group, &views) {
                Some(Outcome::Pair(pair)) => {
                    *counts.verdicts.entry(pair.verdict.as_str()).or_default() += 1;
                    pairs.push(pair);
                }
                Some(Outcome::Excluded(entry)) => {
                    *counts.exclusions.entry(entry.reason.as_str()).or_default() += 1;
                    excluded.push(entry);
                }
                None => {}
            }
        }
    }
    counts.pairs = pairs.len();
    counts.excluded = excluded.len();
    HistoryReport {
        schema: HISTORY_SCHEMA,
        status: if counts.runs == 0 {
            "empty"
        } else {
            "reported"
        },
        counts,
        runs: views.iter().map(RunEntry::from_view).collect(),
        pairs,
        excluded,
    }
}

/// Groups run indices by skill and mode, newest run first inside each group.
fn groups(views: &[RunView<'_>]) -> BTreeMap<(String, &'static str), Vec<usize>> {
    let mut grouped: BTreeMap<(String, &'static str), Vec<usize>> = BTreeMap::new();
    for (index, view) in views.iter().enumerate() {
        grouped
            .entry((view.run.skill_name.clone(), view.run.mode.as_str()))
            .or_default()
            .push(index);
    }
    for indices in grouped.values_mut() {
        indices.sort_by(|left, right| views[*right].run.id.cmp(&views[*left].run.id));
    }
    grouped
}

/// What one group produced: a comparable pair, or the reason it was excluded.
enum Outcome {
    Pair(PairEntry),
    Excluded(Excluded),
}

/// Pairs one group's newest run with its newest eligible earlier run.
fn compare_group(
    key: &(String, &'static str),
    indices: &[usize],
    views: &[RunView<'_>],
) -> Option<Outcome> {
    let (skill, mode) = key;
    let candidate_view = &views[*indices.first()?];
    let candidate = candidate_view.run;
    let exclusion = |reason: Exclusion, detail: String| {
        Some(Outcome::Excluded(Excluded {
            skill: skill.clone(),
            mode,
            candidate_id: candidate.id,
            reason,
            detail,
        }))
    };
    let Some(digest) = candidate_view.digest() else {
        return exclusion(
            Exclusion::IdentityMissing,
            format!("run {} predates comparison identities", candidate.id),
        );
    };
    if candidate_view
        .version()
        .is_some_and(|version| version != IDENTITY_VERSION)
    {
        return exclusion(
            Exclusion::UnsupportedIdentityVersion,
            format!(
                "run {} carries identity schema {}, this binary compares {IDENTITY_VERSION}",
                candidate.id,
                candidate_view.version().unwrap_or_default()
            ),
        );
    }
    let Some(&nearest) = indices.get(1) else {
        return exclusion(Exclusion::NoBaseline, "no earlier run recorded".to_owned());
    };
    let eligible: Vec<usize> = indices[1..]
        .iter()
        .copied()
        .filter(|index| views[*index].digest() == Some(digest))
        .collect();
    if eligible.len() > 1 {
        return exclusion(
            Exclusion::AmbiguousBaseline,
            format!(
                "{} earlier runs share this identity: {}",
                eligible.len(),
                eligible
                    .iter()
                    .take(NAMED_FIELDS)
                    .map(|index| views[*index].run.id.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
    let Some(&baseline) = eligible.first() else {
        // The nearest earlier run decides the reason: a row recorded before
        // identities existed is missing evidence, a row that carries a
        // different identity measured different conditions.
        if views[nearest].digest().is_none() {
            return exclusion(
                Exclusion::IdentityMissing,
                format!(
                    "baseline run {} predates comparison identities",
                    views[nearest].run.id
                ),
            );
        }
        return exclusion(
            Exclusion::IdentityChanged,
            changed_fields(&views[nearest], &views[*indices.first()?]),
        );
    };
    let base = &views[baseline];
    if let Some(reason) = evidence_gap(base, &views[*indices.first()?], mode) {
        return exclusion(Exclusion::InsufficientEvidence, reason);
    }
    let (Some(baseline_rate), Some(candidate_rate)) = (base.run.pass_rate, candidate.pass_rate)
    else {
        return exclusion(
            Exclusion::InsufficientEvidence,
            "a run recorded no pass rate".to_owned(),
        );
    };
    let tolerance = crate::eval_integrity::BAR_TOLERANCE;
    let delta = candidate_rate - baseline_rate;
    Some(Outcome::Pair(PairEntry {
        skill: skill.clone(),
        mode,
        baseline_id: base.run.id,
        candidate_id: candidate.id,
        baseline_pass_rate: baseline_rate,
        candidate_pass_rate: candidate_rate,
        delta,
        tolerance,
        verdict: verdict(delta, tolerance),
        subject_changed: base.subject() != candidate_view.subject(),
    }))
}

/// Whether a pair's evidence is too thin to support a recommendation.
fn evidence_gap(baseline: &RunView<'_>, candidate: &RunView<'_>, mode: &str) -> Option<String> {
    for view in [baseline, candidate] {
        if view.run.pass_rate.is_none() {
            return Some(format!("run {} recorded no pass rate", view.run.id));
        }
        if view.run.graded == 0 {
            return Some(format!("run {} graded no assertion", view.run.id));
        }
        if view.text(&["protocol", "lift"]) == Some("measured")
            && view.run.without_pass_rate.is_none()
        {
            return Some(format!(
                "run {} declared lift measured but recorded no baseline rate",
                view.run.id
            ));
        }
    }
    if mode == EvalMode::Agent.as_str() {
        for view in [baseline, candidate] {
            let trials = view.digit(&["protocol", "trials"]).unwrap_or_default();
            if trials < MIN_AGENT_TRIALS {
                return Some(format!(
                    "run {} declared {trials} agent trial(s); at least {MIN_AGENT_TRIALS} are needed as a sample",
                    view.run.id
                ));
            }
        }
    }
    None
}

/// Materiality verdict for one delta: the blessed bar tolerance decides.
fn verdict(delta: f64, tolerance: f64) -> Verdict {
    if delta > tolerance {
        Verdict::Improvement
    } else if delta < -tolerance {
        Verdict::Regression
    } else {
        Verdict::NoChange
    }
}

/// Names the identity fields that differ between two runs.
fn changed_fields(baseline: &RunView<'_>, candidate: &RunView<'_>) -> String {
    let (Some(left), Some(right)) = (baseline.identity.as_ref(), candidate.identity.as_ref())
    else {
        return "an earlier run carries no readable identity".to_owned();
    };
    let mut left_fields = BTreeMap::new();
    let mut right_fields = BTreeMap::new();
    flatten("", left, &mut left_fields);
    flatten("", right, &mut right_fields);
    let mut changed: Vec<String> = left_fields
        .keys()
        .chain(right_fields.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|key| left_fields.get(*key) != right_fields.get(*key))
        .map(|key| {
            format!(
                "{key}: {} -> {}",
                left_fields.get(key).map_or("absent", String::as_str),
                right_fields.get(key).map_or("absent", String::as_str)
            )
        })
        .collect();
    changed.sort();
    let more = changed.len().saturating_sub(NAMED_FIELDS);
    changed.truncate(NAMED_FIELDS);
    format!(
        "{}{}",
        changed.join("; "),
        if more > 0 {
            format!(" (+{more} more)")
        } else {
            String::new()
        }
    )
}

/// Flattens a JSON document into dotted leaf paths.
fn flatten(prefix: &str, value: &serde_json::Value, out: &mut BTreeMap<String, String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten(&path, nested, out);
            }
        }
        other => {
            let rendered = match other {
                serde_json::Value::Array(items) => items
                    .iter()
                    .map(serde_json::Value::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
                scalar => scalar.to_string(),
            };
            out.insert(prefix.to_owned(), rendered);
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
