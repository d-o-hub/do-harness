//! The sweep's write boundary re-reads the rule it resolved (#880).
//!
//! The sweep resolves `[pr] author_policy` once, before its first `gh` call
//! (#519), and seals that resolution into the merge evidence (#891). A
//! repository that tightens the rule while the sweep is still collecting has
//! decided that this merge may not happen, so the boundary re-reads the
//! authority immediately before the write and refuses a snapshot sealed under
//! the earlier rule.
//!
//! The fake `gh` runs `view_hook.sh` before serving a `pr view`, which is what
//! lets this fixture change the checkout *between* the sweep's initial
//! resolution and its write step.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
use serde_json::{Value, json};

#[cfg(unix)]
mod support;
#[cfg(unix)]
use support::pr_sweep::{
    mutations, one_pr_list, run_sweep, setup, write_author_policy_config, write_pr_list, write_view,
};

/// Rewrites the eligibility declaration to `tightened` on every view.
#[cfg(unix)]
fn tighten_policy_mid_run(root: &std::path::Path, tightened: &str) {
    std::fs::write(
        root.join("view_hook.sh"),
        format!(
            "cat > \"$MOCK_DIR/do-harness.toml\" <<'POLICY'\n[pr]\nauthor_policy = \"{tightened}\"\nPOLICY\n"
        ),
    )
    .unwrap();
}

/// The control: with no policy change the same fixture merges under the rule it
/// resolved, so the refusal below is caused by the change and nothing else.
#[cfg(unix)]
#[test]
fn the_same_fixture_merges_when_the_rule_stays_put() {
    let (dir, bin) = setup();
    let root = dir.path();
    write_pr_list(root, &one_pr_list(2));
    write_view(root, 2, &json!({}));
    write_author_policy_config(root, "owned-or-external-green");

    let (code, stdout, stderr) = run_sweep(
        root,
        &bin,
        &[
            "pr",
            "sweep",
            "--pr",
            "2",
            "--execute",
            "--merge",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, Some(0), "{stderr} {stdout}");
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    assert_eq!(report["prs"][0]["outcome"], "merged", "{stdout}");
    assert_eq!(
        report["author_policy"], "owned-or-external-green",
        "{stdout}"
    );
}

#[cfg(unix)]
#[test]
fn a_policy_tightened_mid_sweep_stops_the_merge_and_writes_nothing() {
    let (dir, bin) = setup();
    let root = dir.path();
    write_pr_list(root, &one_pr_list(2));
    write_view(root, 2, &json!({}));
    write_author_policy_config(root, "owned-or-external-green");
    tighten_policy_mid_run(root, "owned");

    let (code, stdout, stderr) = run_sweep(
        root,
        &bin,
        &[
            "pr",
            "sweep",
            "--pr",
            "2",
            "--execute",
            "--merge",
            "--format",
            "json",
        ],
    );
    assert_eq!(
        code,
        Some(0),
        "a blocked PR is a report, not a crash: {stderr}"
    );
    let report: Value = serde_json::from_str(&stdout).expect("JSON report");
    let pr = &report["prs"][0];
    assert_eq!(
        pr["outcome"], "blocked",
        "a rule change is a hard stop, not a deferral: {stdout}"
    );
    assert_eq!(pr["reasons"][0]["code"], "policy_changed", "{stdout}");
    assert!(
        pr["reasons"][0]["next_step"]
            .as_str()
            .is_some_and(|step| step.contains("pr sweep")),
        "the refusal names the validation that resolves it: {stdout}"
    );
    assert_eq!(
        mutations(root),
        [] as [String; 0],
        "no branch update, no comment, no merge: {stdout}"
    );
}

#[cfg(unix)]
#[test]
fn explicit_config_overrides_legacy_root_through_merge_recheck() {
    let (dir, bin) = setup();
    let root = dir.path();
    support::pr_sweep::external_green_pr(root, 2);
    std::fs::write(root.join("do-harness.toml"), "[harness]\n").unwrap();
    let other = tempfile::tempdir().unwrap();
    let file = other.path().join("migrated.toml");
    std::fs::write(
        &file,
        "schema-version = 1\nlanguage = \"rust\"\n[pr]\nauthor_policy = \"owned-or-external-green\"\n",
    )
    .unwrap();

    for mode in [&["--dry-run"][..], &["--execute", "--merge"]] {
        let mut args = vec!["pr", "sweep", "--pr", "2", "--format", "json"];
        args.extend_from_slice(mode);
        args.extend(["--config", file.to_str().unwrap()]);
        let (code, stdout, stderr) = run_sweep(root, &bin, &args);
        assert_eq!(code, Some(0), "{stderr} {stdout}");
        let report: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(report["author_policy"], "owned-or-external-green");
        if mode.contains(&"--execute") {
            assert_eq!(report["prs"][0]["outcome"], "merged", "{stdout}");
        } else {
            assert_eq!(mutations(root), [] as [String; 0]);
        }
    }
}

#[cfg(unix)]
#[test]
fn missing_or_invalid_explicit_config_fails_before_inventory() {
    let (dir, bin) = setup();
    let root = dir.path();
    write_author_policy_config(root, "owned");
    let file = root.join("override.toml");
    for contents in [None, Some("[pr]\nauthor_policy = \"typo\"\n")] {
        if let Some(text) = contents {
            std::fs::write(&file, text).unwrap();
        }
        let (code, _, stderr) = run_sweep(
            root,
            &bin,
            &[
                "pr",
                "sweep",
                "--all",
                "--dry-run",
                "--config",
                file.to_str().unwrap(),
            ],
        );
        assert_eq!(code, Some(2), "{stderr}");
        assert!(stderr.contains("override.toml"), "{stderr}");
        assert!(!root.join("gh_calls.txt").exists());
    }
}
