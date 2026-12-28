//! Tests for the isolation policy, the executor probe, and the fail-closed
//! refusal (#805).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use super::{Network, Policy, Request, TRUSTED_LOCAL, shell_quote, verify, wrap};
use crate::eval::agent_isolation_probe::{parse_evidence, verify_in};
use crate::eval::agent_tests::agent_case_json;
use crate::eval::eval_tests::{VALID_SKILL_MD, fixture_root};
use crate::eval::{EvalOpts, run_eval};
use crate::report::Format;

/// A template that runs the target in a plain bash, inheriting everything.
fn passthrough() -> String {
    "bash -c {cmd}".to_owned()
}

/// A template whose bash sources a stub that cannot read the probe canaries.
///
/// The stub is sourced through `BASH_ENV`, so it needs no executable bit and
/// works on every host with bash: the executor's environment is what denies
/// the reads, which is exactly what the probe is meant to observe.
fn denying_executor(dir: &Path) -> String {
    let stub = dir.join("deny_cat.sh");
    fs::write(
        &stub,
        "cat() {\n  case \"$1\" in\n    *grader-*|*.do-harness-isolation-probe-*) return 1 ;;\n  \
         esac\n  local line\n  while IFS= read -r line || [ -n \"$line\" ]; do printf '%s\\n' \
         \"$line\"; done < \"$1\"\n}\n",
    )
    .unwrap();
    format!(
        "BASH_ENV={} bash -c {{cmd}}",
        shell_quote(&stub.display().to_string())
    )
}

/// A template whose bash cannot read any file at all.
fn blind_executor(dir: &Path) -> String {
    let stub = dir.join("blind_cat.sh");
    fs::write(&stub, "cat() { return 1; }\n").unwrap();
    format!(
        "BASH_ENV={} bash -c {{cmd}}",
        shell_quote(&stub.display().to_string())
    )
}

fn request(executor: &str, network: Network) -> Request {
    Request {
        executor: Some(executor.to_owned()),
        network,
    }
}

fn inputs() -> crate::eval::grading::FixtureInputs {
    crate::eval::grading::FixtureInputs {
        version: 2,
        source: "declared",
        declared: 1,
    }
}

#[test]
fn network_parse_refuses_unknown_values() {
    assert_eq!(Network::parse("blocked").unwrap().as_str(), "blocked");
    assert_eq!(Network::parse("inherited").unwrap().as_str(), "inherited");
    let err = Network::parse("open").expect_err("unknown reach refused");
    assert!(err.to_string().contains("blocked"), "{err}");
}

#[test]
fn wrap_requires_the_command_placeholder() {
    let err = wrap("bwrap --unshare-all", Path::new("/tmp/root"), "true")
        .expect_err("a template without {cmd} cannot run a trial");
    assert!(err.to_string().contains("{cmd}"), "{err}");
}

#[test]
fn wrap_quotes_root_and_command() {
    let wrapped = wrap(
        "x --bind {root} {root} -- bash -c {cmd}",
        Path::new("/tmp/it's here"),
        "printf 'hi'",
    )
    .unwrap();
    assert!(wrapped.contains("'/tmp/it'\\''s here'"), "{wrapped}");
    assert!(wrapped.contains("'printf '\\''hi'\\'''"), "{wrapped}");
}

#[test]
fn evidence_requires_denied_canaries_and_the_permitted_input() {
    let denied = |grader, host, input, net| {
        parse_evidence(
            &format!("grader={grader}\nhost={host}\ninput={input}\n"),
            net,
        )
    };
    let good = denied("unreadable", "unreadable", "readable", false).unwrap();
    assert!(good.satisfies(Network::Blocked));
    assert!(good.satisfies(Network::Inherited));
    assert_eq!(
        good.violations(Network::Blocked),
        Vec::<&'static str>::new()
    );

    let readable_grader = denied("readable", "unreadable", "readable", false).unwrap();
    assert!(!readable_grader.satisfies(Network::Inherited));
    assert!(
        readable_grader
            .violations(Network::Inherited)
            .join(";")
            .contains("grader-path")
    );

    let reachable = denied("unreadable", "unreadable", "readable", true).unwrap();
    assert!(!reachable.satisfies(Network::Blocked));
    assert!(
        reachable
            .violations(Network::Blocked)
            .join(";")
            .contains("loopback")
    );
    assert!(reachable.satisfies(Network::Inherited));

    let no_input = denied("unreadable", "unreadable", "unreadable", false).unwrap();
    assert!(!no_input.satisfies(Network::Inherited));
    assert!(
        no_input
            .violations(Network::Inherited)
            .join(";")
            .contains("permitted input")
    );
}

#[test]
fn a_denying_executor_is_verified_with_endpoint_evidence() {
    let stub_dir = tempfile::tempdir().unwrap();
    let host = tempfile::tempdir().unwrap();
    let request = request(&denying_executor(stub_dir.path()), Network::Inherited);
    let evidence = verify_in(&request, &[], host.path())
        .expect("a denying executor verifies")
        .expect("isolated runs carry evidence");
    assert_eq!(evidence.grader, "unreadable");
    assert_eq!(evidence.host, "unreadable");
    assert_eq!(evidence.input, "readable");
    assert_eq!(evidence.net, "reachable");
    // The host canary must not survive the probe in the host-state root.
    assert_eq!(
        fs::read_dir(host.path()).unwrap().count(),
        0,
        "host canary left behind"
    );
}

#[test]
fn a_passthrough_executor_is_refused() {
    let host = tempfile::tempdir().unwrap();
    let request = request(&passthrough(), Network::Inherited);
    let err = verify_in(&request, &[], host.path()).expect_err("a readable canary is a leak");
    let message = err.to_string();
    assert!(message.contains("grader-path canary"), "{message}");
    assert!(message.contains("never falling back"), "{message}");
    assert_eq!(
        fs::read_dir(host.path()).unwrap().count(),
        0,
        "a refused run must still clean up its host canary"
    );
}

#[test]
fn a_blocked_network_request_refuses_a_reachable_endpoint() {
    let stub_dir = tempfile::tempdir().unwrap();
    let host = tempfile::tempdir().unwrap();
    let request = request(&denying_executor(stub_dir.path()), Network::Blocked);
    let err = verify_in(&request, &[], host.path()).expect_err("loopback reach must be refused");
    assert!(err.to_string().contains("loopback"), "{err}");
}

#[test]
fn an_executor_that_hides_the_permitted_input_is_refused() {
    let stub_dir = tempfile::tempdir().unwrap();
    let host = tempfile::tempdir().unwrap();
    let request = request(&blind_executor(stub_dir.path()), Network::Inherited);
    let err = verify_in(&request, &[], host.path())
        .expect_err("an unreadable workspace is not isolation");
    assert!(err.to_string().contains("permitted input"), "{err}");
}

#[test]
fn a_probe_that_cannot_run_is_refused() {
    let host = tempfile::tempdir().unwrap();
    let request = request("exit 9; bash -c {cmd}", Network::Inherited);
    let err =
        verify_in(&request, &[], host.path()).expect_err("a broken executor cannot be verified");
    assert!(err.to_string().contains("could not run"), "{err}");
}

#[test]
fn trusted_local_needs_no_probe() {
    let request = Request {
        executor: None,
        network: Network::Inherited,
    };
    assert!(verify(&request, &[]).expect("nothing to verify").is_none());
}

#[test]
fn the_policy_digest_covers_the_declaration() {
    let base = Policy::trusted_local(&[]);
    assert_eq!(base.requested, TRUSTED_LOCAL);
    assert_eq!(base.effective, TRUSTED_LOCAL);
    assert_eq!(base.executor, "local-bash");
    assert_eq!(base.digest.len(), 64);
    assert!(base.probe.is_none());

    let with_credential = Policy::trusted_local(&["TOKEN".to_owned()]);
    assert_ne!(
        base.digest, with_credential.digest,
        "credentials are part of the declaration"
    );
    assert_eq!(with_credential.credentials, vec!["TOKEN".to_owned()]);

    let declared = Policy::isolated(
        &request("bwrap --unshare-all -- bash -c {cmd}", Network::Blocked),
        parse_evidence(
            "grader=unreadable\nhost=unreadable\ninput=readable\n",
            false,
        )
        .unwrap(),
        &["TOKEN".to_owned()],
        Some(&inputs()),
    );
    assert_eq!(declared.requested, "isolated");
    assert_eq!(declared.effective, "isolated");
    assert!(
        declared.executor.starts_with("sha256:"),
        "{}",
        declared.executor
    );
    assert!(
        !declared.executor.contains("bwrap"),
        "the template text must not enter the report"
    );
    assert!(declared.probe.is_some());
    assert_ne!(
        declared.digest, with_credential.digest,
        "isolation level, executor, network and inputs are part of the declaration"
    );
}

#[test]
fn the_report_serializes_the_isolation_policy() {
    let report = crate::eval::grading::report_from_outcome(
        "test-skill",
        "ok",
        crate::eval::grading::GradeOutcome::empty(),
        1,
        Vec::new(),
    );
    let json = crate::eval::render::report_json(
        "test-skill",
        &report,
        do_harness_types::EvalMode::Deterministic,
    );
    assert_eq!(json["isolation_level"], "trusted-local");
    assert_eq!(json["isolation"]["requested"], "trusted-local");
    assert_eq!(json["isolation"]["effective"], "trusted-local");
    assert_eq!(json["isolation"]["executor"], "local-bash");
    assert_eq!(json["isolation"]["network"], "inherited");
    assert_eq!(json["isolation"]["probe"], serde_json::Value::Null);
    let digest = json["isolation"]["policy_digest"].as_str().unwrap();
    assert_eq!(digest.len(), 64);
}

#[tokio::test]
async fn an_unsupported_executor_launches_zero_trials() {
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&agent_case_json(&["exists:answer.txt"])),
    );
    let marker = dir.path().join("launched");
    let agent = format!("printf ok > answer.txt; printf '' > {}", marker.display());
    let err = run_eval(
        dir.path(),
        EvalOpts {
            skill: None,
            bless: false,
            list_skills: false,
            fail_fast: false,
            dry_run: false,
            format: Format::Text,
            approver: Some("test-approver"),
            no_lift: true,
            agent_cmd: Some(&agent),
            agent_env: &[],
            agent_executor: Some("exit 9; bash -c {cmd}"),
            agent_network: None,
            agent_timeout_secs: 30,
            strict_fixtures: false,
            trials: 1,
            drift: false,
            plan: None,
            history: None,
            compare: None,
            root_selection: crate::eval::RootSelection::NestedOnly,
            agent_model: None,
        },
    )
    .await
    .expect_err("an unverifiable executor must refuse the run");
    assert!(
        err.to_string().contains("could not run") || err.to_string().contains("unsupported"),
        "{err:#}"
    );
    assert!(!marker.exists(), "an unsupported executor launched a trial");
}

#[tokio::test]
async fn a_verified_executor_runs_the_trial_under_its_isolation() {
    let stub_dir = tempfile::tempdir().unwrap();
    let dir = fixture_root(
        VALID_SKILL_MD,
        Some(&agent_case_json(&["exists:answer.txt"])),
    );
    let executor = denying_executor(stub_dir.path());
    run_eval(
        dir.path(),
        EvalOpts {
            skill: None,
            bless: false,
            list_skills: false,
            fail_fast: false,
            dry_run: false,
            format: Format::Text,
            approver: Some("test-approver"),
            no_lift: true,
            agent_cmd: Some("printf ok > answer.txt"),
            agent_env: &[],
            agent_executor: Some(&executor),
            agent_network: Some("inherited"),
            agent_timeout_secs: 30,
            strict_fixtures: false,
            trials: 1,
            drift: false,
            plan: None,
            history: None,
            compare: None,
            root_selection: crate::eval::RootSelection::NestedOnly,
            agent_model: None,
        },
    )
    .await
    .expect("a verified executor runs the trial");
}
