//! Acceptance test for bounded check-run annotation collection (#972).
//!
//! `GitHub` has no bulk annotation endpoint, so readiness pays one `gh api`
//! call per check run — twice, because the head and the verified base are both
//! observed. The fake `gh` here charges a second for every annotations read, so
//! a sequential fetch cannot finish inside the budget while a bounded one can.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::time::{Duration, Instant};

mod support;

#[cfg(unix)]
use support::pr_readiness::{fake_gh_router, run_pr};

/// Check runs the fixture reports: twice the concurrency bound, so a bounded
/// fetch needs more than one batch and a sequential one needs `CHECK_RUNS`.
#[cfg(unix)]
const CHECK_RUNS: u64 = 16;

/// Wall clock the fake API charges for one annotations read.
#[cfg(unix)]
const READ_SECONDS: u64 = 1;

/// The longest a bounded fetch may take. Sequential reads need
/// `CHECK_RUNS * 2 * READ_SECONDS` (one pass for the head, one for the base).
#[cfg(unix)]
const BUDGET: Duration = Duration::from_secs(12);

/// Writes a green check-run suite whose required contexts are satisfied, so the
/// snapshot under measurement is the ordinary one rather than an early refusal.
#[cfg(unix)]
fn write_check_runs(root: &Path) {
    let runs: Vec<serde_json::Value> = (1..=CHECK_RUNS)
        .map(|index| {
            let name = match index {
                1 => "pr-required".to_owned(),
                2 => "semver".to_owned(),
                other => format!("job-{other}"),
            };
            let id = 100 + index;
            serde_json::json!({
                "id": id,
                "name": name,
                "status": "completed",
                "conclusion": "success",
                "app": { "id": 15368, "slug": "github-actions" },
                "html_url": format!("https://github.com/acme/widget/runs/{id}"),
            })
        })
        .collect();
    std::fs::write(
        root.join("check_runs.json"),
        serde_json::json!({ "total_count": CHECK_RUNS, "check_runs": runs }).to_string(),
    )
    .unwrap();
}

#[cfg(unix)]
#[test]
fn annotation_reads_overlap_instead_of_running_sequentially() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = fake_gh_router(root);

    std::fs::write(
        root.join("view.json"),
        r#"{"number": 4001, "baseRefName": "main", "headRefOid": "headannot", "mergeStateStatus": "CLEAN", "mergeable": "MERGEABLE"}"#,
    )
    .unwrap();
    write_check_runs(root);
    std::fs::write(root.join("annotations.json"), "[]").unwrap();
    std::fs::write(root.join("record_annotations"), "").unwrap();
    std::fs::write(root.join("annotations_sleep"), READ_SECONDS.to_string()).unwrap();

    let started = Instant::now();
    let (_code, _stdout, stderr) = run_pr(root, &bin, &["pr", "ready", "4001", "--format", "json"]);
    let elapsed = started.elapsed();

    let calls = std::fs::read_to_string(root.join("annotations_calls.txt")).unwrap();
    let reads: Vec<&str> = calls.lines().filter(|line| !line.is_empty()).collect();
    let mut distinct = reads.clone();
    distinct.sort_unstable();
    distinct.dedup();

    assert_eq!(
        distinct.len() as u64,
        CHECK_RUNS,
        "every check run must be read exactly once per commit: {}",
        distinct.join("\n")
    );
    assert_eq!(
        reads.len() as u64,
        CHECK_RUNS * 2,
        "the head and the verified base each observe every check run: {}",
        reads.join("\n")
    );
    assert!(
        elapsed < BUDGET,
        "annotation reads stayed sequential: {} reads of {READ_SECONDS}s took {elapsed:?} (budget {BUDGET:?})\n{stderr}",
        reads.len()
    );
}
