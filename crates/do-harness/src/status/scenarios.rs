use super::{EvidenceState, StatusReport};
use crate::evidence::EvidenceDocument;
use crate::scenarios::ScenarioOutcome;

/// Revises a green decision when enforced scenarios lack recorded evidence.
///
/// An enforcing set is only green with recorded scenario outcomes for the
/// *configured inventory*: a non-empty array is not enough, because an artifact
/// recorded under an older mapping could carry a subset (a scenario added since)
/// or a superset (one removed since) and still look complete. Without the exact
/// identity set the run that produced the artifact never exercised the current
/// contract, and a recorded non-pass outcome is a failure the fingerprints
/// cannot express.
pub(super) fn revise(
    decision: &mut StatusReport,
    mapping: Option<&crate::scenarios::Mapping>,
    document: &EvidenceDocument,
    set: Option<&str>,
) {
    let Some(mapping) = mapping.filter(|mapping| mapping.enforces()) else {
        return;
    };
    // A stale or missing artifact is already red for a reason the operator must
    // fix first (rerun), and its scenario rows describe an older input snapshot.
    if matches!(
        decision.state,
        EvidenceState::Stale | EvidenceState::Missing
    ) {
        return;
    }
    let expected = mapping.identities();
    let recorded: std::collections::BTreeSet<(&str, &str)> = document
        .scenario_results
        .iter()
        .map(|result| (result.requirement.as_str(), result.scenario.as_str()))
        .collect();
    if document.signal_set.as_deref() != set || recorded != expected {
        decision.state = EvidenceState::Missing;
        "scenario_evidence_missing".clone_into(&mut decision.reason);
        decision.recovery = Some(super::recovery::recovery_command(set));
        return;
    }
    // Only a scenario row explains a scenario failure: a sensor that failed keeps
    // its own reason, because that is the more fundamental defect.
    let sensors_clean = document.summary.fail == 0 && document.summary.skip == 0;
    if sensors_clean
        && document
            .scenario_results
            .iter()
            .any(|result| result.outcome != ScenarioOutcome::Passed)
    {
        decision.state = EvidenceState::Red;
        "scenario_checks_failed".clone_into(&mut decision.reason);
    }
}
