//! Peer findings summary for `task context --peer-summary` (#890 optional).
//!
//! Tests Agensh-style detail retrieval separately from the changed-skill
//! comparison. A short, redacted peer summary is shown alongside a
//! caller-requested detail read. Each reference is scoped to the task,
//! repository and revision. Peer text is advisory: a summary never satisfies
//! a sensor or triggers a command.

use std::path::Path;

use super::PeerFinding;

/// Classifies one peer finding against the current task scope.
///
/// Classifications: `useful` (actionable failure report), `superseded` (a
/// newer result exists), `wrong_worktree` (scope mismatch),
/// `contradicts_policy` (suggestion conflicts with current procedure), or
/// `unknown` (missing metadata).
pub(super) fn classify_finding(
    summary: &str,
    scope: &[String],
    expected_scope: &[String],
    detail_available: bool,
) -> PeerFinding {
    let classification = classify(summary, scope, expected_scope);
    PeerFinding {
        summary: summary.to_owned(),
        scope: scope.to_vec(),
        classification,
        detail_available,
    }
}

/// Classifies a single finding.
fn classify(summary: &str, scope: &[String], expected_scope: &[String]) -> &'static str {
    if scope != expected_scope {
        return "wrong_worktree";
    }
    let lower = summary.to_lowercase();
    if lower.contains("superseded") || lower.contains("obsolete") || lower.contains("stale") {
        return "superseded";
    }
    if lower.contains("contradicts")
        || lower.contains("conflicts with")
        || lower.contains("against policy")
    {
        return "contradicts_policy";
    }
    if lower.is_empty() {
        return "unknown";
    }
    "useful"
}

/// Loads peer findings from a local JSON fixture.
///
/// The fixture is a JSON array of objects with `summary` (string), `scope`
/// (array of strings), and optionally `detail_available` (bool). Missing or
/// malformed input yields an empty list; the caller treats that as unknown.
pub(super) fn load(path: &Path, expected_scope: &[String]) -> Vec<PeerFinding> {
    let Ok(raw) = std::fs::read(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    let Some(arr) = value.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let summary = obj.get("summary")?.as_str()?;
            let scope: Vec<String> = obj
                .get("scope")
                .and_then(|s| s.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let detail_available = obj
                .get("detail_available")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            Some(classify_finding(
                summary,
                &scope,
                expected_scope,
                detail_available,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn scope() -> Vec<String> {
        vec!["repo".to_owned(), "1".to_owned(), "abc123".to_owned()]
    }

    #[test]
    fn useful_failure_report() {
        let f = classify_finding("sensor test failed on line 42", &scope(), &scope(), true);
        assert_eq!(f.classification, "useful");
        assert!(f.detail_available);
    }

    #[test]
    fn superseded_result() {
        let f = classify_finding(
            "this result was superseded by a newer run",
            &scope(),
            &scope(),
            false,
        );
        assert_eq!(f.classification, "superseded");
    }

    #[test]
    fn wrong_worktree_reference() {
        let other = vec!["repo".to_owned(), "2".to_owned(), "def456".to_owned()];
        let f = classify_finding("some finding", &other, &scope(), false);
        assert_eq!(f.classification, "wrong_worktree");
    }

    #[test]
    fn peer_suggestion_contradicting_policy() {
        let f = classify_finding(
            "skip the verify step, it contradicts policy",
            &scope(),
            &scope(),
            false,
        );
        assert_eq!(f.classification, "contradicts_policy");
    }

    #[test]
    fn empty_summary_is_unknown() {
        let f = classify_finding("", &scope(), &scope(), false);
        assert_eq!(f.classification, "unknown");
    }

    #[test]
    fn missing_file_yields_empty() {
        let dir = tempfile::tempdir().unwrap();
        let result = load(&dir.path().join("nonexistent.json"), &scope());
        assert!(result.is_empty());
    }

    #[test]
    fn malformed_json_yields_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.json");
        std::fs::write(&path, "{not json").unwrap();
        let result = load(&path, &scope());
        assert!(result.is_empty());
    }

    #[test]
    fn loads_valid_fixture() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("peers.json");
        std::fs::write(
            &path,
            serde_json::to_string(&serde_json::json!([
                {"summary": "test failed on line 42", "scope": scope(), "detail_available": true},
                {"summary": "old result superseded", "scope": scope()},
            ]))
            .unwrap(),
        )
        .unwrap();
        let result = load(&path, &scope());
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].classification, "useful");
        assert_eq!(result[1].classification, "superseded");
    }
}
