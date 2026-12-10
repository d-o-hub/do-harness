//! Deadline discipline for the shipped sensor config.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// The shipped config gives every sensor a bounded deadline, and the inherited
/// default is short enough to fail a wedged sensor in minutes rather than hours.
///
/// The pre-push hook once sat silent for hours: the default budget was one hour
/// per sensor and nothing printed which sensor was in flight (#767).
#[tokio::test(flavor = "current_thread")]
// The constant is the point: raising the inherited budget back to an hour is
// exactly the regression this test exists to catch, so the comparison is not
// the kind of tautology the lint is aimed at.
#[allow(clippy::assertions_on_constants)]
async fn the_shipped_config_gives_every_sensor_a_bounded_deadline() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cfg = load(&root, Some(&root.join("do-harness.toml")))
        .await
        .expect("load the shipped config");

    assert!(
        DEFAULT_SENSOR_TIMEOUT_SECS <= 600,
        "the inherited budget is {DEFAULT_SENSOR_TIMEOUT_SECS}s; an hour is not a deadline"
    );

    let mut unbounded: Vec<String> = Vec::new();
    for sensor in &cfg.sensors {
        let budget = sensor.timeout.unwrap_or(DEFAULT_SENSOR_TIMEOUT_SECS);
        if budget == 0 || budget > 1800 {
            unbounded.push(format!("{}: {budget}s", sensor.name));
        }
    }
    assert!(
        unbounded.is_empty(),
        "sensors without a bounded deadline (declare `timeout = <secs>`): {unbounded:?}"
    );

    // A cold compile outruns the inherited default, so the two heaviest checks
    // state their own budget instead of relying on it.
    for name in ["clippy", "test"] {
        let sensor = cfg
            .sensors
            .iter()
            .find(|sensor| sensor.name == name)
            .unwrap_or_else(|| panic!("{name} is missing from the shipped config"));
        assert!(
            sensor.timeout.is_some_and(|secs| secs >= 600),
            "{name} must declare its own budget of at least 600s"
        );
    }
}
