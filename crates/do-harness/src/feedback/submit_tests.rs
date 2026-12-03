#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{RECEIPTS_PATH, load_receipts, store_receipt};
use crate::feedback::types::SubmissionReceipt;

const CORRUPT: &str = "{ not json";

fn receipt(fingerprint: &str) -> SubmissionReceipt {
    SubmissionReceipt {
        fingerprint: fingerprint.to_owned(),
        target_repo: "owner/repo".to_owned(),
        issue_number: 7,
        issue_url: "https://github.com/owner/repo/issues/7".to_owned(),
        timestamp: 1,
        status: "created".to_owned(),
    }
}

#[test]
fn missing_receipts_load_as_empty() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(load_receipts(root.path()).unwrap().len(), 0);
}

#[test]
fn corrupt_receipts_are_an_error_and_never_overwritten() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join(RECEIPTS_PATH);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, CORRUPT).unwrap();

    assert!(load_receipts(root.path()).is_err());
    assert!(store_receipt(root.path(), &receipt("fp")).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), CORRUPT);
}

#[test]
fn stored_receipts_round_trip_without_temp_leftovers() {
    let root = tempfile::tempdir().unwrap();
    store_receipt(root.path(), &receipt("a")).unwrap();
    store_receipt(root.path(), &receipt("b")).unwrap();
    store_receipt(root.path(), &receipt("a")).unwrap();

    assert_eq!(load_receipts(root.path()).unwrap().len(), 2);
    let dir = root.path().join(RECEIPTS_PATH);
    assert!(!dir.with_file_name("receipts.json.tmp").exists());
}
