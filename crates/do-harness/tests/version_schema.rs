//! SDK schema-negotiation contract for the `version --format json` envelope.
//!
//! The SDKs compare the advertised `sdk_schema_version` integer to their own
//! `SCHEMA_VERSION` and fail closed on mismatch. This test pins the CLI side
//! of that contract: the field must be present in the JSON envelope and be a
//! JSON number equal to the SDK's `SCHEMA_VERSION` (1).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;

use serde_json::Value;

#[test]
fn version_json_declares_schema_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_do-harness"))
        .args(["version", "--format", "json"])
        .output()
        .expect("spawn do-harness version --format json");
    assert!(
        output.status.success(),
        "do-harness version --format json failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let value: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|err| panic!("version json is not valid JSON: {err}\n{stdout}"));

    let schema = value
        .get("sdk_schema_version")
        .unwrap_or_else(|| panic!("missing sdk_schema_version in version json:\n{stdout}"));
    assert!(
        schema.is_number(),
        "sdk_schema_version must be a JSON number, got {schema:?}"
    );
    assert_eq!(schema, &Value::from(1u8), "sdk_schema_version must be 1");
}
