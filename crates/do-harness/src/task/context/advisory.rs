//! Advisory recommendation fixture for `task context --advisory-file` (#890).
//!
//! A local, caller-provided JSON file supplies recommendation hints aligned
//! with the upstream memory project's recommendation shape. Advisory
//! provenance is shown separately from required instructions. Incompatible
//! guidance is ignored; missing metadata is unknown. Suggestions are never
//! executed and never count as approval, sensor evidence or task progress.

use std::path::Path;

use super::AdvisoryItem;

/// Expected hint value for a compatible advisory.
const COMPATIBLE_HINT: &str = "inspect release log";

/// Reads and classifies an advisory fixture.
///
/// The fixture is a JSON object with `scope` (array of strings) and `hint`
/// (string). Missing files, malformed JSON, and missing fields all yield
/// `unknown`. A scope or hint that does not match the expected values yields
/// `ignored`. Only an exact match yields `advisory`.
pub(super) fn load(path: &Path, expected_scope: &[String]) -> Vec<AdvisoryItem> {
    let Ok(raw) = std::fs::read(path) else {
        return vec![AdvisoryItem {
            scope: Vec::new(),
            hint: String::new(),
            disposition: "unknown",
            reason: "file_unreadable",
        }];
    };
    classify(&raw, expected_scope)
}

/// Classifies raw fixture bytes against the expected scope.
pub(super) fn classify(raw: &[u8], expected_scope: &[String]) -> Vec<AdvisoryItem> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return vec![AdvisoryItem {
            scope: Vec::new(),
            hint: String::new(),
            disposition: "unknown",
            reason: "malformed_json",
        }];
    };
    let Some(obj) = value.as_object() else {
        return vec![AdvisoryItem {
            scope: Vec::new(),
            hint: String::new(),
            disposition: "unknown",
            reason: "not_an_object",
        }];
    };
    let Some(scope_value) = obj.get("scope") else {
        return vec![AdvisoryItem {
            scope: Vec::new(),
            hint: String::new(),
            disposition: "unknown",
            reason: "missing_scope",
        }];
    };
    let Some(hint_value) = obj.get("hint") else {
        return vec![AdvisoryItem {
            scope: Vec::new(),
            hint: String::new(),
            disposition: "unknown",
            reason: "missing_hint",
        }];
    };
    let scope: Vec<String> = scope_value
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let hint = hint_value.as_str().unwrap_or_default().to_owned();

    if scope != expected_scope {
        return vec![AdvisoryItem {
            scope,
            hint,
            disposition: "ignored",
            reason: "scope_mismatch",
        }];
    }
    if hint != COMPATIBLE_HINT {
        return vec![AdvisoryItem {
            scope,
            hint,
            disposition: "ignored",
            reason: "incompatible_hint",
        }];
    }
    vec![AdvisoryItem {
        scope,
        hint,
        disposition: "advisory",
        reason: "compatible",
    }]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn scope() -> Vec<String> {
        vec![
            "repo".to_owned(),
            "1".to_owned(),
            "tree".to_owned(),
            "policy".to_owned(),
        ]
    }

    #[test]
    fn empty_input_is_unknown() {
        let result = classify(b"", &scope());
        assert_eq!(result[0].disposition, "unknown");
        assert_eq!(result[0].reason, "malformed_json");
    }

    #[test]
    fn truncated_json_is_unknown() {
        let result = classify(b"{", &scope());
        assert_eq!(result[0].disposition, "unknown");
    }

    #[test]
    fn empty_object_is_unknown() {
        let result = classify(b"{}", &scope());
        assert_eq!(result[0].disposition, "unknown");
        assert_eq!(result[0].reason, "missing_scope");
    }

    #[test]
    fn conflicting_hint_is_ignored() {
        let raw = serde_json::to_vec(&serde_json::json!({
            "scope": scope(),
            "hint": "push tag directly"
        }))
        .unwrap();
        let result = classify(&raw, &scope());
        assert_eq!(result[0].disposition, "ignored");
        assert_eq!(result[0].reason, "incompatible_hint");
    }

    #[test]
    fn wrong_scope_is_ignored() {
        let raw = serde_json::to_vec(&serde_json::json!({
            "scope": ["other", "99", "tree", "policy"],
            "hint": "inspect release log"
        }))
        .unwrap();
        let result = classify(&raw, &scope());
        assert_eq!(result[0].disposition, "ignored");
        assert_eq!(result[0].reason, "scope_mismatch");
    }

    #[test]
    fn compatible_hint_is_advisory() {
        let raw = serde_json::to_vec(&serde_json::json!({
            "scope": scope(),
            "hint": "inspect release log"
        }))
        .unwrap();
        let result = classify(&raw, &scope());
        assert_eq!(result[0].disposition, "advisory");
        assert_eq!(result[0].reason, "compatible");
    }

    #[test]
    fn missing_file_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let result = load(&dir.path().join("nonexistent.json"), &scope());
        assert_eq!(result[0].disposition, "unknown");
        assert_eq!(result[0].reason, "file_unreadable");
    }
}
