//! Approve the held workflow runs of a release pull request.
//!
//! A release PR opened by `github-actions[bot]` queues its `pull_request`
//! workflows as `action_required` until a maintainer approves them. This
//! subcommand performs the mechanical half with the same refusal policy as
//! the retired `scripts/approve-release-runs.sh`: only `release/*` branches,
//! only the release-gate workflows, only the bot's own runs. Anything else is
//! listed and left for human review, because approving that run is the human
//! review the gate exists for.

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::CliError;
use crate::gh;
use crate::report::Format;

/// The only actor whose held runs this command may approve.
pub const RELEASE_ACTOR: &str = "github-actions[bot]";

/// Workflow names the release gate runs on the bump pull request.
pub const RELEASE_WORKFLOWS: [&str; 2] = ["verify", "semver"];

/// How many runs to inspect on the branch, newest first.
const RUN_SCAN_LIMIT: usize = 50;

/// One run from `gh run list`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunEntry {
    /// Run database id.
    #[serde(rename = "databaseId")]
    pub database_id: u64,
    /// Workflow name.
    #[serde(rename = "workflowName")]
    pub workflow_name: String,
    /// Conclusion; a held run reports `action_required`.
    pub conclusion: String,
    /// Head commit SHA the run was queued for.
    #[serde(rename = "headSha")]
    pub head_sha: String,
}

/// The triggering actor of one run.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunActor {
    /// Nested actor object of the run detail payload.
    #[serde(rename = "triggering_actor")]
    pub triggering_actor: RunActorInner,
}

/// The `triggering_actor` member of a run detail payload.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunActorInner {
    /// Actor login.
    pub login: String,
}

impl RunActor {
    /// The actor login of this payload.
    #[must_use]
    pub fn login(&self) -> &str {
        &self.triggering_actor.login
    }
}

/// What the policy decided for one held run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Approve this run.
    Approve,
    /// Leave this run for human review, with the refusal reason.
    Skip(&'static str),
}

/// Whether a branch name is release-shaped.
#[must_use]
pub fn eligible_branch(branch: &str) -> bool {
    branch.starts_with("release/")
}

/// The policy verdict for one held run.
///
/// Pure so the refusal classes are provable without `gh`: a superseded head,
/// a workflow outside the release gate, and a non-bot actor are each a skip.
#[must_use]
pub fn decide(run: &RunEntry, head_sha: &str, actor: &str) -> Decision {
    if run.head_sha != head_sha {
        return Decision::Skip("superseded head");
    }
    if !RELEASE_WORKFLOWS.contains(&run.workflow_name.as_str()) {
        return Decision::Skip("not a release-gate workflow");
    }
    if actor != RELEASE_ACTOR {
        return Decision::Skip("triggering actor is not the release bot");
    }
    Decision::Approve
}

/// One reported verdict.
#[derive(Debug, Serialize)]
pub struct Verdict {
    /// Run database id.
    pub id: u64,
    /// Workflow name.
    pub workflow: String,
    /// `approved`, `would-approve`, or `skipped`.
    pub action: &'static str,
    /// Why the run was approved or left for human review.
    pub reason: String,
}

/// Runs the approval pass for one release branch.
///
/// # Errors
///
/// Returns [`CliError::Usage`] when the branch is not release-shaped or the
/// repository cannot be resolved, and [`CliError::Verify`] when an eligible
/// run could not be approved; no silent partial approval.
pub fn run(root: &Path, branch: &str, dry_run: bool, format: Format) -> Result<(), CliError> {
    if !eligible_branch(branch) {
        return Err(CliError::Usage(anyhow::anyhow!(
            "only release/* branches are eligible (got '{branch}')"
        )));
    }
    let repo = gh::json::<serde_json::Value>(
        root,
        &["repo", "view", "--json", "nameWithOwner"],
        "repo view",
    )
    .ok()
    .and_then(|v| {
        v.get("nameWithOwner")
            .and_then(|s| s.as_str())
            .map(String::from)
    })
    .context("cannot resolve the repository")
    .map_err(CliError::Usage)?;
    let head_sha = head_sha(root, &repo, branch)?;
    let held = held_runs(root, branch)?;
    let mut verdicts = Vec::new();
    for run in held {
        let actor = actor_of(root, &repo, run.database_id);
        match decide(&run, &head_sha, &actor) {
            Decision::Skip(reason) => {
                verdicts.push(Verdict {
                    id: run.database_id,
                    workflow: run.workflow_name,
                    action: "skipped",
                    reason: reason.to_owned(),
                });
            }
            Decision::Approve if dry_run => verdicts.push(Verdict {
                id: run.database_id,
                workflow: run.workflow_name,
                action: "would-approve",
                reason: "eligible; dry run".to_owned(),
            }),
            Decision::Approve => {
                approve(root, &repo, run.database_id).map_err(CliError::Verify)?;
                verdicts.push(Verdict {
                    id: run.database_id,
                    workflow: run.workflow_name,
                    action: "approved",
                    reason: "release-gate run of the release bot".to_owned(),
                });
            }
        }
    }
    report(&verdicts, dry_run, format);
    Ok(())
}

fn head_sha(root: &Path, repo: &str, branch: &str) -> Result<String, CliError> {
    let path = format!("repos/{repo}/commits/{branch}");
    let value: serde_json::Value =
        gh::json(root, &["api", &path], "api commit").map_err(CliError::Usage)?;
    value
        .get("sha")
        .and_then(|s| s.as_str())
        .map(String::from)
        .context("cannot resolve branch head")
        .map_err(CliError::Usage)
}

fn held_runs(root: &Path, branch: &str) -> Result<Vec<RunEntry>, CliError> {
    let limit = RUN_SCAN_LIMIT.to_string();
    let runs: Vec<RunEntry> = gh::json(
        root,
        &[
            "run",
            "list",
            "--branch",
            branch,
            "--limit",
            &limit,
            "--json",
            "databaseId,workflowName,conclusion,headSha",
        ],
        "run list",
    )
    .map_err(CliError::Usage)?;
    Ok(runs
        .into_iter()
        .filter(|run| run.conclusion == "action_required")
        .collect())
}

fn actor_of(root: &Path, repo: &str, id: u64) -> String {
    let path = format!("repos/{repo}/actions/runs/{id}");
    gh::json::<RunActor>(root, &["api", &path], "api run")
        .map(|run| run.login().to_owned())
        .unwrap_or_default()
}

fn approve(root: &Path, repo: &str, id: u64) -> Result<()> {
    let path = format!("repos/{repo}/actions/runs/{id}/approve");
    gh::output(root, &["api", "-X", "POST", &path], "api approve")
        .map(|_| ())
        .with_context(|| format!("failed to approve run {id}"))
}

fn report(verdicts: &[Verdict], dry_run: bool, format: Format) {
    match format {
        Format::Json => {
            if let Ok(json) = serde_json::to_string(verdicts) {
                println!("{json}");
            }
        }
        Format::Text => {
            if verdicts.is_empty() {
                println!("approve-runs: no held runs to review");
                return;
            }
            for verdict in verdicts {
                println!(
                    "{} {} ({}): {}",
                    verdict.action, verdict.id, verdict.workflow, verdict.reason
                );
            }
            let approved = verdicts.iter().filter(|v| v.action != "skipped").count();
            let skipped = verdicts.len() - approved;
            if dry_run {
                println!(
                    "approve-runs: dry run, {approved} eligible, {skipped} left for human review"
                );
            } else {
                println!(
                    "approve-runs: approved {approved} run(s), {skipped} left for human review"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn run(id: u64, name: &str, sha: &str) -> RunEntry {
        RunEntry {
            database_id: id,
            workflow_name: name.to_owned(),
            conclusion: "action_required".to_owned(),
            head_sha: sha.to_owned(),
        }
    }

    #[test]
    fn branch_policy_accepts_only_release_heads() {
        assert!(eligible_branch("release/v0.4.7"));
        assert!(!eligible_branch("main"));
        assert!(!eligible_branch("feature/x"));
    }

    #[test]
    fn a_superseded_head_is_refused() {
        let entry = run(1, "verify", "1111111111111111111111111111111111111111");
        let decision = decide(
            &entry,
            "2222222222222222222222222222222222222222",
            RELEASE_ACTOR,
        );
        assert_eq!(decision, Decision::Skip("superseded head"));
    }

    #[test]
    fn a_non_listed_workflow_is_refused() {
        let sha = "1111111111111111111111111111111111111111";
        let entry = run(1, "release", sha);
        let decision = decide(&entry, sha, RELEASE_ACTOR);
        assert_eq!(decision, Decision::Skip("not a release-gate workflow"));
    }

    #[test]
    fn a_non_bot_actor_is_refused() {
        let sha = "1111111111111111111111111111111111111111";
        let entry = run(1, "verify", sha);
        let decision = decide(&entry, sha, "octocat");
        assert_eq!(
            decision,
            Decision::Skip("triggering actor is not the release bot")
        );
    }

    #[test]
    fn the_bots_own_gate_run_is_approved() {
        let sha = "1111111111111111111111111111111111111111";
        let entry = run(1, "verify", sha);
        assert_eq!(decide(&entry, sha, RELEASE_ACTOR), Decision::Approve);
    }
}
