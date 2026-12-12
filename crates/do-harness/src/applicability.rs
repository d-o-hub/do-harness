//! Change-aware sensor selection with explanations.
//!
//! The harness — never the model — decides which sensors the current change
//! needs. Sensors without `when-changed` are always applicable. Selection is
//! deterministic: same config plus same changed files yields the same
//! selected/skipped split with the same reasons.

use serde::{Deserialize, Serialize};

use crate::changes::ChangedFiles;
use crate::config::SensorSpec;

/// A sensor the current change requires, with its selection reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selected {
    /// Sensor name as configured.
    pub name: String,
    /// Why it was selected (matching pattern, no constraint, fail-closed).
    pub reason: String,
}

/// A sensor the current change does not require, with its skip reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    /// Sensor name as configured.
    pub name: String,
    /// Why it was skipped (no configured path matched).
    pub reason: String,
}

/// Deterministic applicability split for one candidate sensor list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// Applicable sensors, in candidate order.
    pub selected: Vec<Selected>,
    /// Inapplicable sensors, in candidate order.
    pub skipped: Vec<Skipped>,
}

impl Selection {
    /// Names of the selected sensors, in candidate order.
    #[must_use]
    pub fn selected_names(&self) -> Vec<String> {
        self.selected.iter().map(|s| s.name.clone()).collect()
    }
}

/// Reason recorded when change discovery failed and every sensor was kept.
pub const FAIL_CLOSED_REASON: &str = "change discovery failed; selected fail-closed";

/// Reason recorded when selection runs without `--changed`.
pub const UNFILTERED_REASON: &str = "change filtering disabled; always applicable";

/// `empty_reason` verdict for an intentionally empty change-filtered
/// selection: every changed path is a declared generated artifact
/// (`generated-paths` in `do-harness.toml`), so no `when-changed` set can
/// match it by configuration (#811).
pub const GENERATED_REASON: &str = "generated";

/// Whether a change-filtered selection that picked no sensor is intentional:
/// every changed path matches one of the `generated_paths` globs.
///
/// Unfiltered runs, empty change sets, and failed discovery never qualify:
/// those stay plain VACUOUS so a coverage gap cannot hide behind the
/// generated-artifact verdict. A glob that fails to compile also stays
/// VACUOUS, mirroring the fail-closed treatment of `when-changed` patterns.
#[must_use]
pub fn generated_empty_reason(
    generated_paths: &[String],
    changes: &crate::changes::ChangeSelection,
) -> Option<&'static str> {
    if generated_paths.is_empty()
        || changes.mode == crate::changes::SelectionMode::All
        || changes.changed.discovery_failed
        || changes.changed.files.is_empty()
    {
        return None;
    }
    let matchers: Vec<globset::GlobMatcher> = generated_paths
        .iter()
        .filter_map(|pattern| {
            globset::GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .ok()
                .map(|glob| glob.compile_matcher())
        })
        .collect();
    if matchers.len() != generated_paths.len() {
        return None;
    }
    changes
        .paths()
        .iter()
        .all(|path| matchers.iter().any(|matcher| matcher.is_match(path)))
        .then_some(GENERATED_REASON)
}

/// Splits `candidates` into applicable and inapplicable sensors.
///
/// Deleted paths still match patterns (removing a source file must trigger
/// its checks). When `changed.discovery_failed`, every candidate is selected
/// with [`FAIL_CLOSED_REASON`] (plus the git diagnostic when known) so a
/// required signal can never silently disappear because repository state
/// could not be read.
#[must_use]
pub fn select(candidates: &[&SensorSpec], changed: &ChangedFiles) -> Selection {
    let mut selection = Selection {
        selected: Vec::new(),
        skipped: Vec::new(),
    };
    if changed.discovery_failed {
        let reason = fail_closed_reason(changed);
        for spec in candidates {
            selection.selected.push(Selected {
                name: spec.name.clone(),
                reason: reason.clone(),
            });
        }
        return selection;
    }
    let matchers: Vec<(&SensorSpec, Vec<(String, globset::GlobMatcher)>)> = candidates
        .iter()
        .map(|spec| {
            let compiled = spec
                .when_changed
                .iter()
                .filter_map(|pattern| {
                    globset::GlobBuilder::new(pattern)
                        .literal_separator(true)
                        .build()
                        .ok()
                        .map(|glob| (pattern.clone(), glob.compile_matcher()))
                })
                .collect();
            (*spec, compiled)
        })
        .collect();
    for (spec, compiled) in matchers {
        if spec.when_changed.is_empty() {
            selection.selected.push(Selected {
                name: spec.name.clone(),
                reason: "no applicability constraint (`when-changed` unset)".to_owned(),
            });
            continue;
        }
        if compiled.len() != spec.when_changed.len() {
            // A pattern that compiled at config load must compile here; if
            // it does not, keep the sensor rather than dropping it.
            selection.selected.push(Selected {
                name: spec.name.clone(),
                reason: FAIL_CLOSED_REASON.to_owned(),
            });
            continue;
        }
        let paths: Vec<&str> = changed.paths();
        let hit = compiled
            .iter()
            .find(|(_, matcher)| paths.iter().any(|path| matcher.is_match(path)));
        match hit {
            Some((pattern, _)) => selection.selected.push(Selected {
                name: spec.name.clone(),
                reason: format!("matched `{pattern}`"),
            }),
            None => selection.skipped.push(Skipped {
                name: spec.name.clone(),
                reason: "no configured path matched".to_owned(),
            }),
        }
    }
    selection
}

/// Fail-closed reason for every sensor, naming the git diagnostic when known.
fn fail_closed_reason(changed: &ChangedFiles) -> String {
    match &changed.discovery_error {
        Some(error) => format!("{FAIL_CLOSED_REASON}: {error}"),
        None => FAIL_CLOSED_REASON.to_owned(),
    }
}

#[cfg(test)]
#[path = "applicability_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "applicability_generated_tests.rs"]
mod generated_tests;
