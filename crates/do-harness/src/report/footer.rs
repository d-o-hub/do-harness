//! The report footer and its JSON document.
//!
//! Split out of `report` so the per-sensor rendering and the verdict footer stay
//! separately readable; the split is move-only apart from threading the scenario
//! rows, which only the footer needs.

use super::{Execution, Format, VerifyReport, diag, json_pretty};
use crate::output;

pub(super) fn print(
    report: &VerifyReport,
    format: Format,
    quiet: bool,
    scenarios: &[crate::scenarios::ScenarioResult],
) {
    if report.vacuous {
        let footer = match report.empty_reason.as_deref() {
            Some(crate::applicability::GENERATED_REASON) => {
                "EMPTY (generated): every changed path is a declared generated artifact; \
                 no sensor selects it by configuration, so this run is intentionally \
                 without sensors and is not verification evidence."
            }
            _ => "VACUOUS: no sensors selected; this run is not verification evidence.",
        };
        if format == Format::Json {
            output::err(footer);
        } else {
            output::out(footer);
        }
    } else if report.ok {
        // A reused run is green but produced no fresh observations, so the
        // unconditional pass footer is replaced by an explicit reuse count.
        // Sensors the change selection dropped get the same treatment: their
        // absence is the one thing a green footer would otherwise hide.
        let reused = report
            .sensors
            .iter()
            .filter(|sensor| sensor.execution == Execution::Reused)
            .count();
        let skipped = report
            .selection
            .as_ref()
            .map_or(0, |selection| selection.skipped.len());
        let footer = match (reused, skipped) {
            (0, 0) => "All sensors passed.".to_owned(),
            (0, n) => format!("All sensors passed ({n} skipped by change selection)."),
            (r, 0) => format!("All sensors passed ({r} reused from unchanged inputs)."),
            (r, n) => format!(
                "All sensors passed ({r} reused from unchanged inputs, {n} skipped by change selection)."
            ),
        };
        if !quiet {
            if format == Format::Json {
                output::err(footer);
            } else {
                output::out(footer);
            }
        }
    } else if report
        .sensors
        .iter()
        .all(|sensor| sensor.execution == Execution::Planned)
    {
        // A plan is not evidence: say so explicitly instead of reporting a
        // failure count for sensors that were never spawned.
        let footer = format!(
            "Dry run: {} sensor(s) planned, 0 executed.",
            report.sensors.len()
        );
        if format == Format::Json {
            output::err(&footer);
        } else {
            output::out(&footer);
        }
    } else if !report.failed.is_empty() {
        let footer = format!("Failed sensors: {}", report.failed.join(", "));
        output::err(&footer);
        diag::record(&footer);
    } else if scenarios
        .iter()
        .any(|scenario| scenario.outcome != crate::scenarios::ScenarioOutcome::Passed)
    {
        // A non-passing scenario is a failure of the *contract*, not of a
        // sensor: name the rows so the footer matches the artifact.
        let failed: Vec<&str> = scenarios
            .iter()
            .filter(|scenario| scenario.outcome != crate::scenarios::ScenarioOutcome::Passed)
            .map(|scenario| scenario.scenario.as_str())
            .collect();
        let footer = format!("Scenario checks failed: {}", failed.join(", "));
        output::err(&footer);
        diag::record(&footer);
    }
}

/// Emits the machine-readable document, with the scenario rows alongside the
/// sensor results so a consumer reads one verdict and its contract in one place.
pub(super) fn emit_json(
    report: &VerifyReport,
    scenarios: &[crate::scenarios::ScenarioResult],
) -> anyhow::Result<()> {
    let mut value = serde_json::to_value(report)?;
    if !scenarios.is_empty() {
        value["scenario_results"] = serde_json::to_value(scenarios)?;
    }
    output::out(&json_pretty(&value)?);
    Ok(())
}
