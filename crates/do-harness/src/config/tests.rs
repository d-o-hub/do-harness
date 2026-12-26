#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// Writes a config file into a tempdir and loads it explicitly.
#[tokio::test(flavor = "current_thread")]
async fn parses_valid_config() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            language = "rust"
            [hooks]
            pre-commit = ["fmt", "check"]
            pre-push = []
            [[sensors]]
            name = "fmt"
            argv = ["cargo", "fmt", "--all", "--", "--check"]
            [[sensors]]
            name = "check"
            argv = ["cargo", "check", "--workspace"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load config");
    assert_eq!(cfg.language.as_deref(), Some("rust"));
    assert_eq!(
        cfg.hooks.pre_commit,
        vec!["fmt".to_owned(), "check".to_owned()]
    );
    assert_eq!(cfg.hooks.pre_push.len(), 0);
    assert_eq!(cfg.sensors.len(), 2);
    assert_eq!(
        cfg.sensors[0].argv,
        vec!["cargo", "fmt", "--all", "--", "--check"]
    );
}

/// A hook selection referencing an unknown sensor is rejected at config load.
#[tokio::test(flavor = "current_thread")]
async fn rejects_unknown_sensor_in_hooks() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            language = "rust"
            [hooks]
            pre-commit = ["fmt", "loc"]
            [[sensors]]
            name = "fmt"
            argv = ["cargo", "fmt"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail for dangling pre-commit sensor");
    let err_msg = format!("{err:#}");
    assert!(err_msg.contains("hooks.pre-commit references unknown sensor 'loc'"));
    assert!(err_msg.contains("available: fmt"));

    let text_push = r#"
            language = "rust"
            [hooks]
            pre-push = ["ghost"]
            [[sensors]]
            name = "fmt"
            argv = ["cargo", "fmt"]
        "#;
    std::fs::write(&path, text_push).expect("write config");
    let err_push = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail for dangling pre-push sensor");
    assert!(format!("{err_push:#}").contains("hooks.pre-push references unknown sensor 'ghost'"));
}

/// Unknown top-level keys are rejected by `deny_unknown_fields`.
#[tokio::test(flavor = "current_thread")]
async fn rejects_unknown_fields() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    std::fs::write(&path, "bogus_key = 1\n").expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("bogus_key"));
}

/// Parses new per-sensor fields: retry, timeout, `allow_failure`, `transient_exit_codes`.
#[tokio::test(flavor = "current_thread")]
async fn parses_transient_failure_sensor_options() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [[sensors]]
            name = "links"
            argv = ["bash", "check-links.sh"]
            retry = 3
            timeout = 10
            allow_failure = true
            transient_exit_codes = [75, 429]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load config");
    assert_eq!(cfg.sensors.len(), 1);
    let sensor = &cfg.sensors[0];
    assert_eq!(sensor.name, "links");
    assert_eq!(sensor.retry, Some(3));
    assert_eq!(sensor.timeout, Some(10));
    assert!(sensor.allow_failure);
    assert_eq!(sensor.transient_exit_codes, vec![75, 429]);
}

/// Parses `severity` and folds the deprecated `allow_failure` alias into it.
#[tokio::test(flavor = "current_thread")]
async fn parses_severity_and_allow_failure_alias() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [[sensors]]
            name = "strict"
            argv = ["true"]
            severity = "error"
            [[sensors]]
            name = "noisy"
            argv = ["true"]
            severity = "warn"
            [[sensors]]
            name = "legacy"
            argv = ["true"]
            allow_failure = true
            [[sensors]]
            name = "default"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load config");
    let sensor = |name: &str| cfg.sensors.iter().find(|s| s.name == name).unwrap();
    assert_eq!(sensor("strict").effective_severity(), SensorSeverity::Error);
    assert_eq!(sensor("noisy").effective_severity(), SensorSeverity::Warn);
    assert_eq!(sensor("legacy").effective_severity(), SensorSeverity::Warn);
    assert_eq!(
        sensor("default").effective_severity(),
        SensorSeverity::Error
    );
}

/// `allow_failure = true` combined with an explicit `severity = "error"` is
/// contradictory and rejected at config load.
#[tokio::test(flavor = "current_thread")]
async fn rejects_conflicting_severity_sources() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [[sensors]]
            name = "confused"
            argv = ["true"]
            allow_failure = true
            severity = "error"
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("confused"));
}

/// Parses `artifacts` and `coverage-inputs` per sensor.
#[tokio::test(flavor = "current_thread")]
async fn parses_artifacts_and_coverage_inputs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [[sensors]]
            name = "web"
            argv = ["true"]
            artifacts = ["out/**/*.png", "out/report.json"]
            coverage-inputs = ["scripts/matrix.mjs"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load config");
    assert_eq!(
        cfg.sensors[0].artifacts,
        vec!["out/**/*.png", "out/report.json"]
    );
    assert_eq!(cfg.sensors[0].coverage_inputs, vec!["scripts/matrix.mjs"]);
}

/// An invalid `artifacts` or `coverage-inputs` glob fails at config load.
#[tokio::test(flavor = "current_thread")]
async fn rejects_invalid_artifact_globs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [[sensors]]
            name = "web"
            argv = ["true"]
            artifacts = ["[unclosed"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("artifacts"));
}

/// Unknown fields in [[sensors]] are rejected by `deny_unknown_fields`.
#[tokio::test(flavor = "current_thread")]
async fn rejects_unknown_sensor_fields() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [[sensors]]
            name = "fmt"
            argv = ["cargo", "fmt"]
            unknown_sensor_option = true
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("unknown_sensor_option"));
}

/// A missing default config falls back to the built-in Rust pack.
#[tokio::test(flavor = "current_thread")]
async fn missing_file_returns_rust_default() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = load(dir.path(), None).await.expect("load default");
    assert_eq!(cfg.language, None);
    assert_eq!(
        cfg.hooks.pre_commit,
        vec!["fmt".to_owned(), "loc".to_owned()]
    );
    assert_eq!(cfg.hooks.pre_push.len(), 0);
    assert_eq!(cfg.sensors.len(), 10);
    assert_eq!(cfg.sensor_names().len(), 10);
    assert_eq!(cfg.effective_sensors().len(), 10);
}

/// An unknown language pack identifier is rejected at load time.
#[tokio::test(flavor = "current_thread")]
async fn rejects_unknown_language_pack() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    std::fs::write(&path, "language = \"ruby\"\n").expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("unsupported language pack 'ruby'"));
}

/// The generic pack with no sensors yields an empty sensor list.
#[tokio::test(flavor = "current_thread")]
async fn generic_language_yields_no_effective_sensors() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    std::fs::write(&path, "language = \"generic\"\n").expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load config");
    assert!(cfg.effective_sensors().is_empty());
    assert_eq!(cfg.sensor_names().len(), 0);
}

/// The rust pack with no sensors falls back to the built-in Rust sensors.
#[tokio::test(flavor = "current_thread")]
async fn rust_language_without_sensors_uses_builtin_pack() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    std::fs::write(&path, "language = \"rust\"\n").expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load config");
    assert_eq!(cfg.effective_sensors().len(), 10);
    assert!(cfg.sensor_names().contains(&"clippy".to_owned()));
}

/// Parses `[signal-sets]` and `when-changed` sensor patterns.
#[tokio::test(flavor = "current_thread")]
async fn parses_signal_sets_and_when_changed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [signal-sets]
            feedback = ["fmt", "check"]
            verification = ["fmt", "check", "test"]

            [[sensors]]
            name = "fmt"
            argv = ["cargo", "fmt"]
            when-changed = ["**/*.rs", "Cargo.toml"]

            [[sensors]]
            name = "check"
            argv = ["cargo", "check"]

            [[sensors]]
            name = "test"
            argv = ["cargo", "test"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load config");
    assert_eq!(
        cfg.signal_sets.get("feedback"),
        Some(&vec!["fmt".to_owned(), "check".to_owned()])
    );
    assert_eq!(cfg.sensors[0].when_changed, vec!["**/*.rs", "Cargo.toml"]);
    assert_eq!(cfg.sensors[1].when_changed.len(), 0);
}

/// A signal set referencing an unknown sensor fails config validation.
#[tokio::test(flavor = "current_thread")]
async fn rejects_unknown_sensor_in_signal_set() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [signal-sets]
            feedback = ["ghost"]

            [[sensors]]
            name = "real"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("ghost"));
}

/// Duplicate sensor names inside a signal set are rejected.
#[tokio::test(flavor = "current_thread")]
async fn rejects_duplicate_sensor_in_signal_set() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [signal-sets]
            feedback = ["real", "real"]

            [[sensors]]
            name = "real"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("duplicate"));
}

/// Signal-set names are restricted to path-safe characters.
#[tokio::test(flavor = "current_thread")]
async fn rejects_invalid_signal_set_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [signal-sets]
            "evil/set" = ["real"]

            [[sensors]]
            name = "real"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("invalid signal set name"));
}

/// An invalid `when-changed` glob fails at config load, not at verify time.
#[tokio::test(flavor = "current_thread")]
async fn rejects_invalid_when_changed_glob() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            [[sensors]]
            name = "real"
            argv = ["true"]
            when-changed = ["[unclosed"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("when-changed"));
}

/// A zero `jobs` bound is rejected at config load, not at verify time.
#[tokio::test(flavor = "current_thread")]
async fn rejects_zero_jobs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = "jobs = 0\n";
    std::fs::write(&path, text).expect("write config");
    let err = load(dir.path(), Some(&path))
        .await
        .expect_err("load must fail");
    assert!(format!("{err:#}").contains("jobs"));
}

/// A positive `jobs` bound parses and reaches the loaded config.
#[tokio::test(flavor = "current_thread")]
async fn parses_jobs_bound() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            jobs = 4

            [[sensors]]
            name = "real"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load");
    assert_eq!(cfg.jobs, Some(4));
}
/// A declared `contract_version` parses and reaches the loaded config.
#[tokio::test(flavor = "current_thread")]
async fn parses_declared_contract_version() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            contract_version = "0.1.0"

            [[sensors]]
            name = "real"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load");
    assert_eq!(cfg.contract_version.as_deref(), Some("0.1.0"));
}

/// An absent `contract_version` is the pre-versioning contract (backward
/// compatible): it parses and reads as `None` (`0.0.0`).
#[tokio::test(flavor = "current_thread")]
async fn accepts_missing_contract_version() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            language = "rust"

            [[sensors]]
            name = "real"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load");
    assert!(cfg.contract_version.is_none());
}

/// A malformed `contract_version` is rejected at config load, so an adopter
/// cannot pin a contract version the tool cannot compare.
#[tokio::test(flavor = "current_thread")]
async fn rejects_invalid_contract_version() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    for bad in ["banana", "1.2", "1.2.3.4", "1.2.x", "0.0.0-beta", ""] {
        let text = format!("contract_version = \"{bad}\"\n");
        std::fs::write(&path, text).expect("write config");
        let err = load(dir.path(), Some(&path))
            .await
            .expect_err("load must fail for a malformed contract_version");
        assert!(
            format!("{err:#}").contains("contract_version must be MAJOR.MINOR.PATCH"),
            "unexpected error for {bad:?}: {err:#}"
        );
    }
}

/// The `contract_version` key is distinct from the internal `schema-version`;
/// both parse together.
#[tokio::test(flavor = "current_thread")]
async fn parses_contract_version_alongside_schema_version() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            schema-version = 1
            contract_version = "0.1.0"

            [[sensors]]
            name = "real"
            argv = ["true"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load");
    assert_eq!(cfg.schema_version, 1);
    assert_eq!(cfg.contract_version.as_deref(), Some("0.1.0"));
}

mod eval_plan;
mod loc_scope_cases;
mod sensor_deadlines;
