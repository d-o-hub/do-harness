//! Work-list construction for the sequential PR sweep (#471).
//!
//! The inventory is one read-only `gh pr list` (or `gh pr view` for a
//! single-target sweep). Ordering follows the skill's merge-order reference:
//! stack parents before their children, then oldest-first by creation time,
//! then number as a deterministic tiebreak.
//!
//! Duplicate detection has two stages (#726). Same target branch, same base
//! commit and the same changed-path set only *nominate* a cluster: touching the
//! same file is what a duplicate looks like, not proof that two heads make one
//! change, and two edits to one file routinely share a path list while
//! producing different trees. Authorizing a supersede closure requires the
//! second stage — the conflict-free merge result tree of every member on that
//! base must be equal, computed with the same `git merge-tree` proof the
//! no-tree-effect path uses. When a tree cannot be proved, or the trees differ,
//! the cluster is reported as held and nothing is closed. The keeper rules from
//! the duplicate-clusters reference then rank proven duplicates only.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;

use crate::pr::checks;
use crate::pr::gh::{self, PrListEntry};
use crate::pr::no_effect::{MergeImpact, MergeImpactReport, merge_impact_for_pr};

/// One planned PR with its ordering rank.
#[derive(Debug, Clone)]
pub struct PlannedPr {
    /// List-shaped metadata for the PR.
    pub entry: PrListEntry,
    /// Deterministic processing rank (0 = first).
    #[allow(dead_code)]
    pub rank: usize,
}

/// A duplicate cluster with its chosen keeper.
#[derive(Debug, Clone)]
pub struct Cluster {
    /// The keeper PR number.
    pub keeper: u64,
    /// The other members, to be closed as superseded.
    pub losers: Vec<u64>,
    /// Which documented keeper rule picked the keeper: `a` (green beats red),
    /// `d` (newest rebase), or `tie` (escalation, nothing is closed).
    pub rule: &'static str,
    /// Target branch every member shares, named so a base OID that matches on
    /// a *different* target branch can never authorize a closure.
    pub base_ref_name: String,
    /// Pinned base commit every member shares.
    pub base_ref_oid: String,
    /// Keeper head commit at planning time.
    pub keeper_head: String,
    /// Conflict-free merge result tree every member produces on the base, when
    /// the proof succeeded.
    pub result_tree: Option<String>,
    /// Loser number and head commit at planning time, so the closure can prove
    /// the head has not moved since.
    pub loser_heads: Vec<(u64, String)>,
    /// Why the tree proof is unavailable. A held cluster closes nothing; the
    /// reason is what the report shows instead of a closure.
    pub held: Option<String>,
}

impl Cluster {
    /// Head commit this cluster recorded for `number`, if it is a member.
    #[must_use]
    pub fn planned_head(&self, number: u64) -> Option<&str> {
        if number == self.keeper {
            return Some(&self.keeper_head);
        }
        self.loser_heads
            .iter()
            .find(|(member, _)| *member == number)
            .map(|(_, head)| head.as_str())
    }
}

/// Sorts the open-PR inventory into merge order.
///
/// A PR is a stack child when its base branch is another open PR's head
/// branch; children sort after their parents. Independent PRs sort by
/// `createdAt` then number. The sort is stable, so equal keys keep the list's
/// original (API) order.
pub fn ordered_worklist(entries: Vec<PrListEntry>) -> Vec<PlannedPr> {
    let heads: std::collections::HashSet<String> = entries
        .iter()
        .map(|entry| entry.head_ref_name.clone())
        .collect();
    let mut sorted = entries;
    sorted.sort_by(|a, b| {
        let a_child = heads.contains(&a.base_ref_name);
        let b_child = heads.contains(&b.base_ref_name);
        a_child
            .cmp(&b_child)
            .then_with(|| a.created_at.cmp(&b.created_at))
            .then_with(|| a.number.cmp(&b.number))
    });
    sorted
        .into_iter()
        .enumerate()
        .map(|(rank, entry)| PlannedPr { entry, rank })
        .collect()
}

/// Finds duplicate clusters among authorized PRs.
///
/// Same target branch, same base OID and the same changed-path set nominate a
/// cluster; only an equal conflict-free merge result tree on that base
/// authorizes closing one of its members. The keeper is the first separating
/// rule that applies: green beats red, then the most recently updated branch
/// (the cheapest rebase proxy). When members are still indistinguishable the
/// cluster is reported with `rule: "tie"` and nothing is closed.
///
/// # Errors
///
/// Returns an error when a PR's file set cannot be read; the caller treats
/// that as unavailable evidence, never as an empty cluster set.
pub fn find_clusters(root: &Path, owned: &[PlannedPr]) -> Result<Vec<Cluster>> {
    let mut groups: HashMap<(String, String, Vec<String>), Vec<&PlannedPr>> = HashMap::new();
    for planned in owned {
        let files = gh::pr_file_set(root, planned.entry.number)?;
        groups
            .entry((
                planned.entry.base_ref_name.clone(),
                planned.entry.base_ref_oid.clone(),
                files,
            ))
            .or_default()
            .push(planned);
    }
    let mut clusters = Vec::new();
    for ((base_ref_name, base_ref_oid, _files), members) in &groups {
        if members.len() < 2 {
            continue;
        }
        let mut best: Option<&PlannedPr> = None;
        let mut best_green: Option<bool> = None;
        let mut greens: HashMap<u64, bool> = HashMap::new();
        for member in members {
            let green = checks_green(root, member);
            greens.insert(member.entry.number, green);
            let take = match (best, best_green) {
                (Some(current), Some(current_green)) => {
                    (green && !current_green)
                        || (green == current_green
                            && member.entry.updated_at > current.entry.updated_at)
                }
                _ => true,
            };
            if take {
                best = Some(member);
                best_green = Some(green);
            }
        }
        let Some(keeper_planned) = best else {
            continue;
        };
        let keeper = keeper_planned.entry.number;
        let keeper_green = greens.get(&keeper).copied().unwrap_or(false);
        // The rule is derived from the *selected* keeper, not from whichever
        // comparison happened to run last: a first-member keeper is still a
        // determinate winner when every other member is older.
        let rule = if greens.values().any(|green| *green != keeper_green) {
            "a"
        } else if members.iter().any(|member| {
            member.entry.number != keeper
                && member.entry.updated_at != keeper_planned.entry.updated_at
        }) {
            "d"
        } else {
            "tie"
        };
        if rule == "tie" {
            // Indistinguishable members escalate: no tree proof can rank them.
            continue;
        }
        let mut loser_heads: Vec<(u64, String)> = members
            .iter()
            .filter(|member| member.entry.number != keeper)
            .map(|member| (member.entry.number, member.entry.head_ref_oid.clone()))
            .collect();
        loser_heads.sort_by_key(|(number, _)| *number);
        let keeper_head = keeper_planned.entry.head_ref_oid.clone();
        let (result_tree, held) = match tree_proof(
            root,
            base_ref_name,
            base_ref_oid,
            &keeper_head,
            &loser_heads,
        ) {
            Ok(tree) => (Some(tree), None),
            Err(reason) => (None, Some(reason)),
        };
        clusters.push(Cluster {
            keeper,
            losers: loser_heads.iter().map(|(number, _)| *number).collect(),
            rule,
            base_ref_name: base_ref_name.clone(),
            base_ref_oid: base_ref_oid.clone(),
            keeper_head,
            result_tree,
            loser_heads,
            held,
        });
    }
    // The group map iterates in hash order; a stable report order is part of
    // the contract the JSON consumers read.
    clusters.sort_by_key(|cluster| cluster.keeper);
    Ok(clusters)
}

/// Proves every member of a nominated cluster produces the same merge tree.
///
/// Returns the shared conflict-free result tree on success, or the reason the
/// proof is unavailable. A member whose merge cannot be modelled, or whose tree
/// differs, is *not* a duplicate: the caller reports the reason and closes
/// nothing.
fn tree_proof(
    root: &Path,
    base_ref_name: &str,
    base_ref_oid: &str,
    keeper_head: &str,
    loser_heads: &[(u64, String)],
) -> std::result::Result<String, String> {
    let keeper = merge_impact_for_pr(root, base_ref_oid, base_ref_name, keeper_head);
    let Some(keeper_tree) = proven_tree(&keeper) else {
        return Err(format!(
            "the keeper's merge result tree could not be proved: {}",
            why_unproven(&keeper)
        ));
    };
    for (number, head) in loser_heads {
        let impact = merge_impact_for_pr(root, base_ref_oid, base_ref_name, head);
        let Some(tree) = proven_tree(&impact) else {
            return Err(format!(
                "#{number}'s merge result tree could not be proved: {}",
                why_unproven(&impact)
            ));
        };
        if tree != keeper_tree {
            return Err(format!(
                "#{number} produces tree {tree} on base {base_ref_oid}, not the keeper's {keeper_tree}"
            ));
        }
    }
    Ok(keeper_tree)
}

/// The result tree of a merge that was actually modelled and verified.
fn proven_tree(report: &MergeImpactReport) -> Option<String> {
    if !report.base_verified || report.verdict == MergeImpact::Unknown {
        return None;
    }
    report
        .result_tree
        .clone()
        .filter(|tree| looks_like_object_id(tree))
}

/// A short, stable reason a merge impact could not prove a tree.
fn why_unproven(report: &MergeImpactReport) -> String {
    report
        .reason
        .clone()
        .unwrap_or_else(|| format!("{} ({})", report.verdict, report.evidence))
}

/// Whether a value has the shape of a full SHA-1 or SHA-256 object name.
fn looks_like_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Whether a planned PR's checks currently classify as a full pass.
fn checks_green(root: &Path, planned: &PlannedPr) -> bool {
    matches!(
        checks::evaluate_for_head(root, planned.entry.number, &planned.entry.head_ref_oid, false),
        Ok(report) if report.verdict == checks::Verdict::Pass
    )
}
