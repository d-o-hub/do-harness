//! Regression coverage for sensor environment isolation.
//!
//! A harness launched with cargo inherits the launcher crate's CARGO_* identity
//! variables. Sensors must not see those variables: cargo-derived tools use
//! them to distinguish Cargo external-subcommand dispatch from cargo run.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::process::Command;

#[test]
fn sensor_does_not_inherit_launcher_crate_identity() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    fs::write(
        root.join("do-harness.toml"),
        r#"language = "rust"

[[sensors]]
name = "env-probe"
argv = ["bash", "check-env.sh"]
"#,
    )
    .unwrap();
    fs::write(
        root.join("check-env.sh"),
        r#"#!/usr/bin/env bash
set -eu

if [[ -n "${CARGO_PKG_NAME+x}" ]]; then
    echo "CARGO_PKG_NAME leaked into sensor"
    exit 1
fi
if [[ -n "${CARGO_MANIFEST_DIR+x}" ]]; then
    echo "CARGO_MANIFEST_DIR leaked into sensor"
    exit 1
fi
if [[ "${DO_HARNESS_TEST_KEEP:-}" != "1" ]]; then
    echo "sensor contract variable was removed"
    exit 1
fi
"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_do-harness"))
        .env("LLVM_PROFILE_FILE", "/dev/null")
        .arg("--root")
        .arg(root)
        .args(["verify", "--only", "env-probe"])
        .env("CARGO_PKG_NAME", "do-harness")
        .env("CARGO_MANIFEST_DIR", "/launcher")
        .env("DO_HARNESS_TEST_KEEP", "1")
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "verify failed:
{}
{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("PASS  env-probe"),
        "unexpected verify output: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

/// A configured top-level `[env]` value wins over a same-named inherited one,
/// including when the sensor's environment was filtered by
/// `environment-allowlist`.
///
/// The precedence is intentional (the configuration is the operator's statement
/// about the sensor) but surprising: #673 reported a caller-provided port being
/// replaced by the value `do-harness setup web` wrote into `[env]`, with no
/// diagnostic saying so. The two runs below pin both directions with a neutral
/// variable, so the rule is documented and tested rather than inferred.
#[test]
fn a_configured_env_value_overrides_a_filtered_inherited_one() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    let sensor = r#"#!/usr/bin/env bash
set -eu
printf '%s' "${DO_HARNESS_TEST_PORT:-unset}" > port.txt
"#;
    fs::write(root.join("check-port.sh"), sensor).unwrap();

    let configured = r#"language = "generic"

[env]
DO_HARNESS_TEST_PORT = "3000"

[[sensors]]
name = "port-probe"
argv = ["bash", "check-port.sh"]
environment-allowlist = ["PATH", "DO_HARNESS_TEST_PORT"]
"#;
    let inherited_only = r#"language = "generic"

[[sensors]]
name = "port-probe"
argv = ["bash", "check-port.sh"]
environment-allowlist = ["PATH", "DO_HARNESS_TEST_PORT"]
"#;

    for (config, expected) in [(configured, "3000"), (inherited_only, "3100")] {
        fs::write(root.join("do-harness.toml"), config).unwrap();
        let _ = fs::remove_file(root.join("port.txt"));
        let output = Command::new(env!("CARGO_BIN_EXE_do-harness"))
            .env("LLVM_PROFILE_FILE", "/dev/null")
            .arg("--root")
            .arg(root)
            .args(["verify", "--only", "port-probe"])
            .env("DO_HARNESS_TEST_PORT", "3100")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "verify failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let seen = fs::read_to_string(root.join("port.txt")).unwrap();
        assert_eq!(
            seen, expected,
            "the sensor must see {expected} for its allowlisted port variable"
        );
    }
}
