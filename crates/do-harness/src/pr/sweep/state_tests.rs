#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{ModeRecord, SweepStateV1};

const CORRUPT: &str = "{ truncated";

fn mode() -> ModeRecord {
    ModeRecord {
        dry_run: true,
        execute: false,
        merge: false,
    }
}

#[test]
fn missing_state_loads_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let state = SweepStateV1::load(&dir.path().join("state.json")).unwrap();
    assert!(state.prs.is_empty());
}

#[test]
fn malformed_state_is_an_error_and_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    std::fs::write(&path, CORRUPT).unwrap();

    let error = SweepStateV1::load(&path).unwrap_err();
    assert!(error.to_string().contains("malformed sweep state"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), CORRUPT);
}

#[test]
fn save_is_atomic_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("state.json");
    let state = SweepStateV1::fresh(mode());
    state.save(&path).unwrap();

    assert!(!path.with_file_name("state.json.tmp").exists());
    let loaded = SweepStateV1::load(&path).unwrap();
    assert_eq!(loaded.created_at_unix, state.created_at_unix);
}
