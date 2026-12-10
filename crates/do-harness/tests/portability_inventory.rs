//! The portability inventory must describe the tree it ships with (#684).
//!
//! `plans/invariants.json` records a decision for every script-wrapped sensor:
//! a `native_target` with `status: "native"` once the port landed, or
//! `"planned"` while it has not. Nothing re-derived that record, so it drifted:
//! after `do-harness docs sync` shipped, the inventory still called `docs-sync`
//! planned and recorded 39 shell-routed sensors while `plans/baselines.json`
//! and `do-harness doctor` both said 35.
//!
//! These guards compare the record with the configuration and the ratchet, which
//! is exactly the question a hermetic check can answer. Whether a decision is
//! still *wise* stays a reviewed judgement.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Every configured sensor's `argv`, keyed by name.
fn sensors(root: &Path) -> BTreeMap<String, Vec<String>> {
    let body = std::fs::read_to_string(root.join("do-harness.toml")).expect("read do-harness.toml");
    let parsed: toml::Value = toml::from_str(&body).expect("parse do-harness.toml");
    let mut sensors = BTreeMap::new();
    for table in parsed
        .get("sensors")
        .and_then(toml::Value::as_array)
        .expect("[[sensors]] entries")
    {
        let Some(name) = table.get("name").and_then(toml::Value::as_str) else {
            continue;
        };
        let argv = table
            .get("argv")
            .and_then(toml::Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(toml::Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        sensors.insert(name.to_owned(), argv);
    }
    sensors
}

/// The repository root the test binary was built from.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

/// The portability decision's `inventory` blocks, in the order they appear.
fn portability_inventory(root: &Path) -> Vec<Value> {
    let body = std::fs::read_to_string(root.join("plans/invariants.json")).expect("read decisions");
    let decisions: Vec<Value> = serde_json::from_str(&body).expect("parse decisions");
    decisions
        .into_iter()
        .find(|decision| {
            decision.get("category").and_then(Value::as_str) == Some("portability")
                && decision.get("inventory").is_some()
        })
        .expect("a portability decision with an inventory")
        .get("inventory")
        .and_then(Value::as_array)
        .expect("inventory blocks")
        .clone()
}

/// Sensors routed through a POSIX shell or Python wrapper of `scripts/**` — the
/// quantity `do-harness doctor` ratchets.
fn shell_routed(sensors: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    sensors
        .iter()
        .filter(|(_, argv)| {
            argv.first()
                .is_some_and(|program| matches!(program.as_str(), "bash" | "sh" | "python3"))
                && argv.iter().any(|arg| arg.starts_with("scripts/"))
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// A ported decision names a native route, and a planned one does not: the
/// status is a claim about `do-harness.toml`, so it can be checked against it.
#[test]
fn every_inventory_status_matches_the_configured_route() {
    let root = repo_root();
    let sensors = sensors(&root);
    let entries = &portability_inventory(&root)[1];
    let mut mismatches = Vec::new();
    for entry in entries
        .get("entries")
        .and_then(Value::as_array)
        .expect("ported entries")
    {
        let sensor = entry.get("sensor").and_then(Value::as_str).expect("sensor");
        let status = entry.get("status").and_then(Value::as_str).unwrap_or("");
        let Some(argv) = sensors.get(sensor) else {
            mismatches.push(format!("{sensor}: no such sensor in do-harness.toml"));
            continue;
        };
        let native = argv.first().is_some_and(|program| program == "do-harness");
        match (status, native) {
            ("native", true) | ("planned", false) => {}
            ("native", false) => mismatches.push(format!(
                "{sensor}: recorded native, but do-harness.toml still runs {}",
                argv.first().cloned().unwrap_or_default()
            )),
            ("planned", true) => mismatches.push(format!(
                "{sensor}: recorded planned, but do-harness.toml already runs the native route"
            )),
            _ => mismatches.push(format!("{sensor}: unknown status '{status}'")),
        }
    }
    assert!(
        mismatches.is_empty(),
        "the portability inventory disagrees with do-harness.toml:\n{}",
        mismatches.join("\n")
    );
}

/// The invariant is "every script-wrapped sensor carries a decision", so a new
/// shell-routed sensor without one must fail here rather than drift.
#[test]
fn every_shell_routed_sensor_carries_a_decision() {
    let root = repo_root();
    let routed = shell_routed(&sensors(&root));
    let inventory = portability_inventory(&root);
    let mut decided = BTreeSet::new();
    for block in &inventory[1..] {
        for entry in block
            .get("entries")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(sensor) = entry.get("sensor").and_then(Value::as_str) {
                decided.insert(sensor.to_owned());
            }
        }
    }
    let undecided: Vec<&String> = routed.difference(&decided).collect();
    assert!(
        undecided.is_empty(),
        "shell-routed sensors with no porting decision: {undecided:?}"
    );
}

/// The recorded count is a copy of a derived fact: it must equal both the tree
/// and the ratchet in `plans/baselines.json`, or `doctor` and the record disagree
/// about the same number.
#[test]
fn the_recorded_count_matches_the_tree_and_the_ratchet() {
    let root = repo_root();
    let observed = shell_routed(&sensors(&root)).len();
    let inventory = portability_inventory(&root);
    let recorded = inventory[0]
        .get("count")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .expect("recorded count fits a pointer width");
    let baselines = std::fs::read_to_string(root.join("plans/baselines.json")).expect("baselines");
    let ratchet = serde_json::from_str::<Value>(&baselines).expect("parse baselines")["sensors"]
        ["shell-routed-sensors"]
        .as_u64()
        .and_then(|count| usize::try_from(count).ok())
        .expect("shell-routed-sensors baseline fits a pointer width");
    assert_eq!(
        recorded, observed,
        "the inventory records {recorded} shell-routed sensors; do-harness.toml has {observed}"
    );
    assert_eq!(
        recorded, ratchet,
        "the inventory records {recorded}; plans/baselines.json ratchets {ratchet}"
    );
}
