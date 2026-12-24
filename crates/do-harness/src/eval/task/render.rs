//! Text and JSON rendering for the task-level section of an eval report.
//!
//! Both surfaces describe the same records: the text line carries the compact
//! form a maintainer scans, and the JSON block carries the same numbers with
//! their denominators. Nothing here is derived differently from what
//! [`super::TaskReport::build`] computed.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::{Arm, TaskReport};

/// Format for one optional rate: two decimals, or `n/a` when unavailable.
fn rate_text(value: Option<f64>) -> String {
    value.map_or_else(|| "n/a".to_owned(), |rate| format!("{rate:.2}"))
}

/// The compact task suffix appended to the human-readable report line.
///
/// A single-trial deterministic run with one passing assertion reads
/// `task=1/1 pass@1=1.00`, so the assertion rate and the task rate can never be
/// mistaken for one another; a run that measured nothing reads `task=n/a`.
pub(in crate::eval) fn line_suffix(report: &TaskReport) -> String {
    let Some(with) = report.arm(Arm::WithSkill) else {
        return String::new();
    };
    let mut out = if with.attempts == 0 {
        " task=n/a".to_owned()
    } else {
        format!(" task={}/{}", with.successes, with.attempts)
    };
    // Writing into a String cannot fail, so the results are discarded.
    let _ = write!(out, " pass@1={}", rate_text(with.pass_at_1));
    if report.k > 1 {
        let _ = write!(out, " pass@{}={}", report.k, rate_text(with.pass_at_k));
    }
    if let Some(points) = report.paired.as_ref().and_then(|paired| paired.points) {
        let _ = write!(out, " task_lift={points:+.2}pp");
    }
    out
}

/// Machine-readable task-level evidence, additive to the existing report keys.
///
/// # Panics
///
/// Never: a serialization failure of this plain record cannot happen, and the
/// fallback keeps JSON output well-formed instead of aborting a run.
pub(in crate::eval) fn to_json(report: &TaskReport) -> Value {
    let mut value = serde_json::to_value(report).unwrap_or(Value::Null);
    if let Some(map) = value.as_object_mut() {
        map.insert("policy".to_owned(), json!("required_assertions"));
    }
    value
}
