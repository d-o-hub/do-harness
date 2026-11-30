//! The checked-in Ruff manifest is the shared fixture between this crate and
//! the CLI: both must resolve it to the same argv.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

#[test]
fn the_checked_in_ruff_manifest_resolves_to_the_documented_argv() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("integrations/sensor-plugins/ruff/sensor-plugin.toml");
    let content = std::fs::read_to_string(&fixture).expect("checked-in manifest is readable");
    let entries = do_harness_sensor::Manifest::parse(&content)
        .expect("checked-in manifest is valid")
        .into_entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(
        entries["python.ruff"],
        vec!["ruff".to_owned(), "check".to_owned(), ".".to_owned()]
    );
}
