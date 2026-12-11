//! Tests for the intentional EMPTY (generated) empty-selection verdict (#811).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::changes::{ChangeKind, ChangeSelection, ChangedFile, SelectionMode};

/// Builds a changed-files set from bare paths (all modified).
fn changed(paths: &[&str]) -> ChangedFiles {
    ChangedFiles {
        files: paths
            .iter()
            .map(|path| ChangedFile {
                path: (*path).to_owned(),
                kind: ChangeKind::Modified,
            })
            .collect(),
        discovery_failed: false,
        discovery_error: None,
    }
}

/// A working-tree change set that only touches declared generated paths,
/// with no sensor matching, is the intentional EMPTY (generated) case (#811).
#[test]
fn generated_only_changes_are_the_intentional_empty_case() {
    let patterns = vec!["docs/standards/**".to_owned()];
    let changes = ChangeSelection {
        mode: SelectionMode::WorkingTree,
        changed: changed(&["docs/standards/w3c-status-2026.json"]),
        range: None,
    };

    assert_eq!(
        generated_empty_reason(&patterns, &changes),
        Some(GENERATED_REASON)
    );
}

/// A change outside the generated globs is a coverage gap, not intentional:
/// it stays plain VACUOUS so a missed sensor cannot hide behind the verdict.
#[test]
fn a_non_generated_change_stays_vacuous() {
    let patterns = vec!["docs/standards/**".to_owned()];
    let changes = ChangeSelection {
        mode: SelectionMode::WorkingTree,
        changed: changed(&["docs/standards/w3c-status.json", "src/lib.rs"]),
        range: None,
    };

    assert_eq!(generated_empty_reason(&patterns, &changes), None);
}

/// Unfiltered runs, empty change sets, failed discovery, and an unset
/// `generated-paths` never qualify, whatever the changed paths look like.
#[test]
fn the_generated_verdict_requires_a_filtered_nonempty_change_set() {
    let patterns = vec!["docs/standards/**".to_owned()];
    let generated = changed(&["docs/standards/w3c-status.json"]);

    let unfiltered = ChangeSelection {
        mode: SelectionMode::All,
        changed: generated.clone(),
        range: None,
    };
    assert_eq!(generated_empty_reason(&patterns, &unfiltered), None);

    let empty = ChangeSelection {
        mode: SelectionMode::WorkingTree,
        changed: ChangedFiles::default(),
        range: None,
    };
    assert_eq!(generated_empty_reason(&patterns, &empty), None);

    let failed = ChangedFiles {
        files: generated.files,
        discovery_failed: true,
        discovery_error: Some("git diff failed".to_owned()),
    };
    let failed_discovery = ChangeSelection {
        mode: SelectionMode::WorkingTree,
        changed: failed,
        range: None,
    };
    assert_eq!(generated_empty_reason(&patterns, &failed_discovery), None);

    let no_patterns = ChangeSelection {
        mode: SelectionMode::WorkingTree,
        changed: changed(&["docs/standards/w3c-status.json"]),
        range: None,
    };
    assert_eq!(generated_empty_reason(&[], &no_patterns), None);
}

/// An uncompilable glob fails closed to plain VACUOUS instead of granting
/// the intentional verdict, mirroring `when-changed` pattern handling.
#[test]
fn an_invalid_generated_glob_stays_vacuous() {
    let patterns = vec!["[bad".to_owned()];
    let changes = ChangeSelection {
        mode: SelectionMode::WorkingTree,
        changed: changed(&["anything.txt"]),
        range: None,
    };

    assert_eq!(generated_empty_reason(&patterns, &changes), None);
}
