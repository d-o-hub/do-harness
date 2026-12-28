//! The generated release chain, exercised offline against stubbed publication
//! endpoints (#682).
//!
//! The `release scaffold` generator emits a chain — journal, registry wait,
//! consumer check, receipt — and the workflow graph keeps its ordering (no
//! tag before proof, no merge, no receipt on a partial publication). What
//! the graph cannot prove offline is the *record* the chain leaves: this
//! suite drives the real binary's `release journal record`, `journal check`,
//! and `recovery` through the exact stage sequence the generated workflow
//! records, with observation files standing in for the registry, the
//! Release, and the commit status. No endpoint is contacted: the stubs are
//! the authored JSON a caller collected.
//!
//! The scenarios mirror the generated chain's own failures: a successful
//! control run, a publication that stopped before the Release, a consumer
//! installation that failed, and a retry that must skip the artifacts the
//! journal already proved (#951's publication stages).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use tempfile::TempDir;

mod support;

use support::{harness, run};

/// The adopter the generated chain releases for; a stub, never contacted.
const REPO: &str = "acme/adopter";
const TAG: &str = "v1.4.2";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const RUN: &str = "4242";

/// The registry checksum the stubbed crate publication produced.
const CHECKSUM: &str = "2222222222222222222222222222222222222222222222222222222222222222";
/// The release asset and its digest, as the stubbed observation reports them.
const ASSET: &str = "acme-app-v1.4.2-x86_64-unknown-linux-musl.tar.gz";
const ASSET_DIGEST: &str =
    "sha256:1111111111111111111111111111111111111111111111111111111111111111";

/// A stub workspace: the journal and the observation files are plain values,
/// so no endpoint is ever contacted.
struct Stub {
    _dir: TempDir,
    root: PathBuf,
}

impl Stub {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        Self { _dir: dir, root }
    }

    /// Runs the harness, returning `(exit code, stdout, stderr)`.
    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = harness(&self.root);
        command.args(args);
        run(&mut command)
    }

    /// Runs a command and requires exit 0.
    fn ok(&self, args: &[&str]) -> String {
        let (code, stdout, stderr) = self.run(args);
        assert_eq!(code, Some(0), "{args:?} failed: {stderr}");
        stdout
    }

    /// Records one stage of the generated chain into `journal`.
    fn record(&self, journal: &Path, stage: &str, status: &str, extra: &[&str]) -> String {
        let journal_arg = journal.to_str().unwrap();
        let mut args: Vec<&str> = vec![
            "release",
            "journal",
            "record",
            "--file",
            journal_arg,
            "--stage",
            stage,
            "--status",
            status,
        ];
        if !journal.exists() {
            args.extend([
                "--repository",
                REPO,
                "--tag",
                TAG,
                "--sha",
                SHA,
                "--run",
                RUN,
                "--mode",
                "tagged",
            ]);
        }
        args.extend(extra);
        self.ok(&args)
    }

    /// The stages every generated run records before its first publication:
    /// the preflight, the builds, and the tag verification.
    fn record_run_prefix(&self, journal: &Path) {
        self.record(
            journal,
            "preflight",
            "verified",
            &["--evidence", "tag=v1.4.2"],
        );
        self.record(journal, "build", "verified", &["--evidence", "targets=5"]);
        self.record(
            journal,
            "tag-verification",
            "verified",
            &["--evidence", "tag_target=sha"],
        );
    }

    /// The registry stages of the crate publication.
    fn record_crate_publication(&self, journal: &Path) {
        self.record(
            journal,
            "crate-publication",
            "verified",
            &[
                "--expected",
                "acme-app=1.4.2",
                "--digest",
                &format!("acme-app={CHECKSUM}"),
                "--evidence",
                "registry=crates-io",
            ],
        );
        self.record(
            journal,
            "registry-check",
            "verified",
            &["--expected", "acme-app=1.4.2", "--evidence", "checked=1"],
        );
    }

    /// The `GitHub` Release assets stage.
    fn record_release_assets(&self, journal: &Path) {
        self.record(
            journal,
            "release-assets",
            "verified",
            &[
                "--expected",
                &format!("{ASSET}={ASSET_DIGEST}"),
                "--evidence",
                "assets=1",
            ],
        );
    }

    /// The npm stages the generated receipt job records for an adopter that
    /// publishes no npm packages: skipped, with the reason.
    fn record_npm_skipped(&self, journal: &Path) {
        for stage in ["npm-platform", "npm-meta"] {
            self.record(
                journal,
                stage,
                "skipped",
                &["--reason", "this release publishes no npm packages"],
            );
        }
    }

    /// Reconciles `journal` against a stubbed observation.
    fn recover(&self, journal: &Path, observed: &Path) -> (Option<i32>, String, String) {
        self.run(&[
            "release",
            "recovery",
            "--journal",
            journal.to_str().unwrap(),
            "--observed",
            observed.to_str().unwrap(),
        ])
    }

    /// Writes a stub observation `body` to a file and returns its path.
    fn observation(&self, name: &str, body: &str) -> PathBuf {
        let path = self.root.join(name);
        std::fs::write(&path, body).unwrap();
        path
    }
}

/// The observation of a fully published release: registry, Release, receipt.
fn observation_complete() -> String {
    format!(
        r#"{{
  "repository": "{REPO}",
  "tag": "{TAG}",
  "tag_target_sha": "{SHA}",
  "crates": [
    {{
      "name": "acme-app",
      "version": "1.4.2",
      "checksum": "{CHECKSUM}"
    }}
  ],
  "collected_at": "2026-12-28T11:00:00Z",
  "release": {{
    "immutable": true,
    "assets": [
      {{
        "name": "{ASSET}",
        "digest": "{ASSET_DIGEST}"
      }}
    ]
  }},
  "receipt": {{
    "context": "release/verified/{TAG}",
    "sha": "{SHA}"
  }}
}}"#
    )
}

/// The observation of a publication that stopped after the registry: the
/// crates are live, no Release exists, no receipt was ever posted.
fn observation_partial() -> String {
    format!(
        r#"{{
  "repository": "{REPO}",
  "tag": "{TAG}",
  "tag_target_sha": "{SHA}",
  "crates": [
    {{
      "name": "acme-app",
      "version": "1.4.2",
      "checksum": "{CHECKSUM}"
    }}
  ],
  "collected_at": "2026-12-28T11:00:00Z"
}}"#
    )
}

/// The observation of a release whose channels are live but whose receipt
/// was never posted: everything before the consumer is proved, so the
/// failed consumer installation is the only thing standing in the way.
fn observation_no_receipt() -> String {
    format!(
        r#"{{
  "repository": "{REPO}",
  "tag": "{TAG}",
  "tag_target_sha": "{SHA}",
  "crates": [
    {{
      "name": "acme-app",
      "version": "1.4.2",
      "checksum": "{CHECKSUM}"
    }}
  ],
  "collected_at": "2026-12-28T11:00:00Z",
  "release": {{
    "immutable": true,
    "assets": [
      {{
        "name": "{ASSET}",
        "digest": "{ASSET_DIGEST}"
      }}
    ]
  }}
}}"#
    )
}

/// The observation of a host whose registry view has not caught up yet.
fn observation_delayed() -> String {
    format!(
        r#"{{
  "repository": "{REPO}",
  "tag": "{TAG}",
  "tag_target_sha": "{SHA}",
  "collected_at": "2026-12-28T11:00:00Z"
}}"#
    )
}

/// The successful control: every stage the generated chain records, in the
/// order the workflow drives them, reconciles to a complete release.
#[test]
fn the_successful_control_proves_the_whole_chain() {
    let stub = Stub::new();
    let journal = stub.root.join("journal-control.json");

    stub.record_run_prefix(&journal);
    stub.record_crate_publication(&journal);
    stub.record_release_assets(&journal);
    stub.record_npm_skipped(&journal);
    stub.record(
        &journal,
        "consumer-check",
        "verified",
        &["--evidence", "channels=2"],
    );
    stub.record(
        &journal,
        "receipt",
        "verified",
        &["--evidence", "context=release/verified"],
    );

    let check = stub.ok(&[
        "release",
        "journal",
        "check",
        "--file",
        journal.to_str().unwrap(),
    ]);
    assert!(
        !check.contains("failed") && !check.contains("not verified"),
        "the control journal must be fully verified: {check}"
    );

    let observed = stub.observation("observed-complete.json", &observation_complete());
    let (code, stdout, stderr) = stub.recover(&journal, &observed);
    assert_eq!(code, Some(0), "recovery must accept the control: {stderr}");
    assert!(
        stdout.contains("decision=complete") && stdout.contains("first_unverified=none"),
        "a fully proved chain reconciles to a complete release: {stdout}"
    );
    assert!(
        stdout.contains("authorizes_publication=false"),
        "a journal never authorizes a publication, not even its own: {stdout}"
    );
}

/// A publication that stopped before the Release leaves no receipt a
/// recovery could accept, and a receipt recorded over the failure does not
/// make the release complete.
#[test]
fn a_partial_publication_proves_no_receipt() {
    let stub = Stub::new();
    let journal = stub.root.join("journal-partial.json");

    stub.record_run_prefix(&journal);
    stub.record_crate_publication(&journal);
    stub.record(
        &journal,
        "release-assets",
        "failed",
        &["--reason", "the release create step failed with a 403"],
    );

    let check = stub.ok(&[
        "release",
        "journal",
        "check",
        "--file",
        journal.to_str().unwrap(),
    ]);
    assert!(
        check.contains("release-assets"),
        "the check must name the first stage that is not verified: {check}"
    );

    let observed = stub.observation("observed-partial.json", &observation_partial());
    let (code, stdout, stderr) = stub.recover(&journal, &observed);
    assert_eq!(
        code,
        Some(0),
        "recovery reports, it does not fail: {stderr}"
    );
    assert!(
        stdout.contains("decision=forward-fix"),
        "a failed Release stage is a forward fix, never a completion: {stdout}"
    );
    assert!(
        stdout.contains("first_unverified=release-assets"),
        "the repair starts where the proof stopped: {stdout}"
    );
    assert!(
        stdout.contains("authorizes_publication=false"),
        "a partial publication never authorizes a retry publication: {stdout}"
    );

    // The receipt cannot even be recorded over the failed chain: a release
    // publishes in order, so the journal refuses a verified receipt while an
    // earlier stage is not verified — the record layer's own version of "no
    // completion receipt on partial publication".
    let (code, _stdout, stderr) = stub.run(&[
        "release",
        "journal",
        "record",
        "--file",
        journal.to_str().unwrap(),
        "--stage",
        "receipt",
        "--status",
        "verified",
        "--evidence",
        "context=release/verified",
    ]);
    assert_ne!(
        code,
        Some(0),
        "a receipt must not be recordable over a partial publication"
    );
    assert!(
        stderr.contains("publishes in order"),
        "the refusal must name the ordering rule: {stderr}"
    );
}

/// A consumer-side installation that failed blocks the receipt: the registry
/// and the Release existing is not evidence a consumer can install the
/// release.
#[test]
fn a_failed_consumer_installation_blocks_the_receipt() {
    let stub = Stub::new();
    let journal = stub.root.join("journal-consumer-failed.json");

    stub.record_run_prefix(&journal);
    stub.record_crate_publication(&journal);
    stub.record_release_assets(&journal);
    // The npm stages are skipped for this adopter, so the failed consumer
    // installation is the first stage the remote state cannot prove.
    stub.record_npm_skipped(&journal);
    stub.record(
        &journal,
        "consumer-check",
        "failed",
        &[
            "--reason",
            "cargo add acme-app@1.4.2 resolved to no matching version",
        ],
    );

    let observed = stub.observation("observed-no-receipt.json", &observation_no_receipt());
    let (code, stdout, stderr) = stub.recover(&journal, &observed);
    assert_eq!(
        code,
        Some(0),
        "recovery reports, it does not fail: {stderr}"
    );
    assert!(
        stdout.contains("decision=forward-fix"),
        "a release no consumer could install is a forward fix: {stdout}"
    );
    assert!(
        stdout.contains("first_unverified=consumer-check"),
        "the repair starts at the consumer installation: {stdout}"
    );
    assert!(
        !stdout.contains("decision=complete"),
        "no completion receipt may exist over a failed consumer check: {stdout}"
    );
}

/// A retry skips the artifacts the journal already proved: a verified stage
/// is never downgraded, an invisible registry defers to a bounded retry, and
/// a spent attempt bound turns the retry into a forward fix.
#[test]
fn a_retry_skips_already_verified_artifacts() {
    let stub = Stub::new();
    let journal = stub.root.join("journal-retry.json");

    stub.record_run_prefix(&journal);
    stub.record_crate_publication(&journal);

    // The retry's own diagnosis cannot re-litigate what the first attempt
    // already proved: the journal refuses the downgrade outright.
    let journal_arg = journal.to_str().unwrap();
    let (code, stdout, stderr) = stub.run(&[
        "release",
        "journal",
        "record",
        "--file",
        journal_arg,
        "--stage",
        "crate-publication",
        "--status",
        "failed",
        "--reason",
        "the retry suspected the publication",
    ]);
    assert_ne!(
        code,
        Some(0),
        "a verified stage must never be downgraded by a retry: {stdout}"
    );
    assert!(
        stderr.contains("never downgraded"),
        "the refusal must name the rule: {stderr}"
    );

    // Delayed registry visibility is the bounded retry the propagation
    // delay needs: the stage is merely invisible, so the rerun proposes
    // only what remains unproved.
    let observed = stub.observation("observed-delayed.json", &observation_delayed());
    let (code, stdout, stderr) = stub.recover(&journal, &observed);
    assert_eq!(
        code,
        Some(0),
        "recovery reports, it does not fail: {stderr}"
    );
    assert!(
        stdout.contains("decision=retry") && stdout.contains("first_unverified=crate-publication"),
        "an invisible registry defers to a bounded retry of only that stage: {stdout}"
    );
    assert!(
        stdout.contains("authorizes_publication=false"),
        "the retry itself still publishes through the ordinary pipeline: {stdout}"
    );

    // A spent attempt bound is the same diagnosis with no retry left.
    let journal_spent = stub.root.join("journal-spent.json");
    stub.record(
        &journal_spent,
        "preflight",
        "verified",
        &["--attempt", "3", "--evidence", "tag=v1.4.2"],
    );
    stub.record(
        &journal_spent,
        "build",
        "verified",
        &["--evidence", "targets=5"],
    );
    stub.record(
        &journal_spent,
        "tag-verification",
        "verified",
        &["--evidence", "tag_target=sha"],
    );
    stub.record_crate_publication(&journal_spent);
    let (code, stdout, stderr) = stub.run(&[
        "release",
        "recovery",
        "--journal",
        journal_spent.to_str().unwrap(),
        "--observed",
        observed.to_str().unwrap(),
        "--max-attempts",
        "3",
    ]);
    assert_eq!(
        code,
        Some(0),
        "recovery reports, it does not fail: {stderr}"
    );
    assert!(
        stdout.contains("decision=forward-fix") && stdout.contains("retry_allowed=false"),
        "a spent attempt bound turns the retry into a forward fix: {stdout}"
    );
}
