//! Declared artifact digests and `COVERAGE:` marker recording.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::*;

#[test]
fn artifacts_and_coverage_are_recorded() {
    use sha2::Digest as _;

    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    std::fs::write(dir.path().join("out/report.txt"), b"proof").unwrap();

    let mut cfg = crate::config::rust_default();
    cfg.sensors = vec![crate::config::SensorSpec {
        kind: None,
        fix: None,
        name: "web".into(),
        argv: vec!["true".into()],
        retry: None,
        timeout_justification: None,
        max_output_bytes: None,
        environment_allowlist: None,
        redact_env: Vec::new(),
        timeout: None,
        severity: None,
        allow_failure: false,
        transient_exit_codes: vec![],
        when_changed: vec![],
        artifacts: vec!["out/*.txt".into()],
        environment_inputs: Vec::new(),
        coverage_inputs: vec![],
        inputs: vec![],
    }];
    let report = VerifyReport {
        ok: true,
        root: dir.path().display().to_string(),
        failed: vec![],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        signal_set: None,
        selection: None,
        sensors: vec![crate::report::SensorResult {
            fix: None,
            name: "web".into(),
            ok: true,
            exit_code: Some(0),
            duration_ms: 3,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: "COVERAGE: {\"routes\":2,\"viewports\":3}".into(),
        }],
    };
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &["web".to_owned()],
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(doc.schema_version, EVIDENCE_SCHEMA_VERSION);
    assert_eq!(doc.sensors[0].artifacts.len(), 1);
    assert_eq!(doc.sensors[0].artifacts[0].path, "out/report.txt");
    assert_eq!(
        doc.sensors[0].artifacts[0].sha256,
        hex::encode(sha2::Sha256::digest(b"proof"))
    );
    assert_eq!(
        doc.coverage.get("web"),
        Some(&serde_json::json!({"routes": 2, "viewports": 3}))
    );
    assert_eq!(doc.summary.verdict, "pass");
}

/// A declared artifact glob that matches nothing degrades the sensor to warn.
#[test]
fn missing_declared_artifact_records_warn() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = crate::config::rust_default();
    cfg.sensors = vec![crate::config::SensorSpec {
        kind: None,
        fix: None,
        name: "web".into(),
        argv: vec!["true".into()],
        retry: None,
        timeout_justification: None,
        max_output_bytes: None,
        environment_allowlist: None,
        redact_env: Vec::new(),
        timeout: None,
        severity: None,
        allow_failure: false,
        transient_exit_codes: vec![],
        when_changed: vec![],
        artifacts: vec!["out/*.png".into()],
        environment_inputs: Vec::new(),
        coverage_inputs: vec![],
        inputs: vec![],
    }];
    let report = VerifyReport {
        ok: true,
        root: dir.path().display().to_string(),
        failed: vec![],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        signal_set: None,
        selection: None,
        sensors: vec![crate::report::SensorResult {
            fix: None,
            name: "web".into(),
            ok: true,
            exit_code: Some(0),
            duration_ms: 3,
            severity: crate::config::SensorSeverity::Error,
            allow_failure: false,
            warned: false,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: String::new(),
        }],
    };
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &["web".to_owned()],
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(doc.sensors[0].verdict, "warn");
    assert_eq!(doc.summary.verdict, "fail");
    assert!(!doc.is_strict_clean());
}

/// Build the config/report/selected triple for a one-sensor verdict test.
/// The caller assembles `RunMeta` so the borrow of `cfg` lives long enough.
fn verdict_parts(
    dir: &tempfile::TempDir,
    allow_failure: bool,
    ok: bool,
    warned: bool,
    artifacts_glob: &str,
) -> (crate::config::Config, VerifyReport, Vec<String>) {
    let mut cfg = crate::config::rust_default();
    cfg.sensors = vec![crate::config::SensorSpec {
        kind: None,
        fix: None,
        name: "web".into(),
        argv: vec!["true".into()],
        retry: None,
        timeout_justification: None,
        max_output_bytes: None,
        environment_allowlist: None,
        redact_env: Vec::new(),
        timeout: None,
        severity: None,
        allow_failure,
        transient_exit_codes: vec![],
        when_changed: vec![],
        artifacts: vec![artifacts_glob.into()],
        environment_inputs: Vec::new(),
        coverage_inputs: vec![],
        inputs: vec![],
    }];
    let report = VerifyReport {
        ok,
        root: dir.path().display().to_string(),
        failed: vec![],
        unrunnable: vec![],
        vacuous: false,
        empty_reason: None,
        signal_set: None,
        selection: None,
        sensors: vec![crate::report::SensorResult {
            fix: None,
            name: "web".into(),
            ok,
            exit_code: if ok { Some(0) } else { Some(1) },
            duration_ms: 3,
            severity: crate::config::SensorSeverity::Error,
            allow_failure,
            warned,
            findings: None,
            baseline: None,
            execution: crate::report::Execution::Ran,
            details: crate::report::ExecutionDetails::default(),
            reused_beat_id: None,
            output: String::new(),
        }],
    };
    let selected = vec!["web".to_owned()];
    (cfg, report, selected)
}

/// A mandatory (non-allow_failure) command failure must stay `fail` even when
/// its declared artifacts are missing — the hard failure must not be demoted
/// to `warn` by weak evidence.
#[test]
fn mandatory_failure_with_missing_artifacts_stays_fail() {
    let dir = tempfile::tempdir().unwrap();
    let (cfg, report, selected) = verdict_parts(&dir, false, false, false, "out/*.png");
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &selected,
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(
        doc.sensors[0].verdict, "fail",
        "hard failure must be preserved"
    );
    assert_eq!(doc.summary.verdict, "fail");
    assert_eq!(doc.summary.fail, 1);
    assert_eq!(doc.summary.pass, 0);
    let serialized = serde_json::to_value(&doc.sensors[0]).unwrap();
    assert_eq!(serialized["verdict"], "fail");
}

/// A mandatory failure must stay `fail` even when artifacts exist but are
/// unreadable (e.g. oversized).
#[test]
fn mandatory_failure_with_unreadable_artifacts_stays_fail() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    let file = std::fs::File::create(dir.path().join("out/huge.bin")).unwrap();
    file.set_len(64 * 1024 * 1024 + 1).unwrap();

    let (cfg, report, selected) = verdict_parts(&dir, false, false, false, "out/*.bin");
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &selected,
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(
        doc.sensors[0].verdict, "fail",
        "hard failure must survive unreadable artifacts"
    );
    assert!(
        doc.sensors[0]
            .artifacts
            .iter()
            .any(|a| a.sha256 == "unreadable"),
        "the unreadable artifact must still be recorded"
    );
    assert_eq!(doc.summary.verdict, "fail");
}

/// A mandatory failure with valid artifacts present must still be `fail`.
#[test]
fn mandatory_failure_with_valid_artifacts_stays_fail() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    std::fs::write(dir.path().join("out/report.txt"), b"proof").unwrap();

    let (cfg, report, selected) = verdict_parts(&dir, false, false, false, "out/*.txt");
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &selected,
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(doc.sensors[0].verdict, "fail");
    assert_eq!(doc.sensors[0].artifacts.len(), 1);
    assert_eq!(doc.summary.verdict, "fail");
}

/// An advisory (`allow_failure`) command failure is recorded as `warn`; missing
/// artifacts must not change that — it is already non-pass.
#[test]
fn advisory_failure_with_missing_artifacts_stays_warn() {
    let dir = tempfile::tempdir().unwrap();
    let (cfg, report, selected) = verdict_parts(&dir, true, false, false, "out/*.png");
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &selected,
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(
        doc.sensors[0].verdict, "warn",
        "advisory failure stays warn"
    );
    assert_eq!(doc.summary.verdict, "fail", "summary is still non-pass");
    assert_eq!(doc.summary.fail, 1);
}

/// A passing command with missing declared artifacts is demoted to `warn` —
/// the original behavior this fix preserves for the pass case.
#[test]
fn success_with_missing_artifacts_demotes_to_warn() {
    let dir = tempfile::tempdir().unwrap();
    let (cfg, report, selected) = verdict_parts(&dir, false, true, false, "out/*.png");
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &selected,
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(
        doc.sensors[0].verdict, "warn",
        "pass + missing evidence = warn"
    );
    assert_eq!(doc.summary.verdict, "fail");
    assert_eq!(doc.summary.fail, 1);
    assert_eq!(doc.summary.pass, 0);
}

/// A passing command with valid artifacts stays `pass`.
#[test]
fn success_with_valid_artifacts_stays_pass() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("out")).unwrap();
    std::fs::write(dir.path().join("out/report.txt"), b"proof").unwrap();

    let (cfg, report, selected) = verdict_parts(&dir, false, true, false, "out/*.txt");
    let meta = RunMeta {
        cfg: &cfg,
        config_bytes: None,
        root: dir.path(),
        set: None,
        selected: &selected,
        fingerprints: crate::fingerprint::Fingerprints {
            workspace: "sha256:w".into(),
            policy: "sha256:p".into(),
            config: "sha256:c".into(),
        },
        changed: false,
        selection: None,
        changes: None,
        skipped: Vec::new(),
        task: None,
        record: true,
        started_at: 0,
        finished_at: 1,
        invalidated_reason: None,
    };
    let doc = EvidenceDocument::from_run(&report, &meta);
    assert_eq!(doc.sensors[0].verdict, "pass");
    assert_eq!(doc.summary.verdict, "pass");
    assert_eq!(doc.summary.pass, 1);
    assert_eq!(doc.summary.fail, 0);
}
