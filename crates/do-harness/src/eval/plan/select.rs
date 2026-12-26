//! Path-to-skill selection for `do-harness eval --plan` (#883).
//!
//! Two rules decide a path: it belongs to a skill directory (implicit, so a
//! skill's own guidance needs no mapping), or it matches a declared mapping
//! glob. A mapping's `depends-on` names the mappings a match also implicates,
//! which is how one shared helper selects several skills. What no rule covers
//! is reported rather than dropped: documentation is an omission, and anything
//! else widens the run to the full suite.

use std::collections::{BTreeMap, BTreeSet};

use globset::{GlobBuilder, GlobMatcher};

use crate::changes::{ChangeKind, ChangedFile};
use crate::config::{EvalPlanConfig, EvalPlanMapping};

use super::FALLBACK_PATHS;
use super::POLICY_FILE;
use super::report::{Omission, Selected};

/// One mapping with its compiled matchers and where it was read from.
pub(super) struct Compiled<'a> {
    pub(super) mapping: &'a EvalPlanMapping,
    pub(super) matchers: Vec<GlobMatcher>,
    pub(super) removed_in_head: bool,
}

/// Evidence accumulated for one selected skill.
#[derive(Debug, Default)]
pub(super) struct Evidence {
    pub(super) reasons: BTreeSet<String>,
    pub(super) paths: BTreeSet<String>,
    pub(super) fixtures: BTreeSet<String>,
}

/// Paths no mapping covered, split by classification.
#[derive(Debug, Default)]
pub(super) struct Unmapped {
    /// Executable or unclassified paths: they widen the run.
    pub(super) paths: Vec<String>,
    /// Documentation paths: reported, never a reason to run the suite.
    pub(super) omissions: Vec<Omission>,
}

/// Sorted, normalized repository-relative paths a revision pair changed.
///
/// Both sides of a rename count: the source path is where the old mapping no
/// longer applies, and the destination is where the new one starts.
pub(super) fn changed_paths(changed: &[ChangedFile]) -> Vec<String> {
    let mut paths: BTreeSet<String> = BTreeSet::new();
    for file in changed {
        paths.insert(normalize_path(&file.path));
        if let ChangeKind::Renamed { from } = &file.kind {
            paths.insert(normalize_path(from));
        }
    }
    paths.into_iter().collect()
}

/// Why the plan cannot bound the run to a mapping.
pub(super) fn unmapped_reason(paths: &[String]) -> String {
    let listed: Vec<&str> = paths
        .iter()
        .take(FALLBACK_PATHS)
        .map(String::as_str)
        .collect();
    let more = paths.len().saturating_sub(FALLBACK_PATHS);
    format!(
        "unmapped change(s): {}{}; no mapping covers them, so the full suite runs",
        listed.join(", "),
        if more > 0 {
            format!(" (+{more} more)")
        } else {
            String::new()
        }
    )
}

/// Renders the accumulated evidence into sorted report entries.
pub(super) fn selected_entries(selection: BTreeMap<String, Evidence>) -> Vec<Selected> {
    selection
        .into_iter()
        .map(|(skill, evidence)| Selected {
            skill,
            reasons: evidence.reasons.into_iter().collect(),
            paths: evidence.paths.into_iter().collect(),
            fixtures: evidence.fixtures.into_iter().collect(),
        })
        .collect()
}

/// Selects skills for the changed paths, resolving `depends-on` transitively.
pub(super) fn select(
    compiled: &[Compiled<'_>],
    paths: &[String],
    skills: &[String],
) -> (BTreeMap<String, Evidence>, Unmapped) {
    let mut selection: BTreeMap<String, Evidence> = BTreeMap::new();
    let mut triggered: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    let mut unmapped = Unmapped::default();
    for path in paths {
        if let Some(skill) = skill_directory_owner(path, skills) {
            let evidence = selection.entry(skill.to_owned()).or_default();
            evidence
                .reasons
                .insert("skill directory changed".to_owned());
            evidence.paths.insert(path.clone());
            continue;
        }
        let mut matched = false;
        for (index, entry) in compiled.iter().enumerate() {
            if !entry.matchers.iter().any(|matcher| matcher.is_match(path)) {
                continue;
            }
            matched = true;
            triggered.entry(index).or_default().insert(path.clone());
            record(
                &mut selection,
                path,
                entry.mapping,
                &selection_reason(entry),
            );
        }
        if matched {
            continue;
        }
        if is_documentation(path) {
            unmapped.omissions.push(Omission {
                path: path.clone(),
                reason: "documentation path; no eval mapping applies".to_owned(),
            });
            continue;
        }
        if is_policy_path(path) {
            unmapped.omissions.push(Omission {
                path: path.clone(),
                reason: "the plan table's own file; the base and head mappings are both applied"
                    .to_owned(),
            });
            continue;
        }
        unmapped.paths.push(path.clone());
    }
    apply_dependencies(compiled, &triggered, &mut selection);
    unmapped.paths.sort();
    unmapped.paths.dedup();
    unmapped
        .omissions
        .sort_by(|left, right| left.path.cmp(&right.path));
    (selection, unmapped)
}

/// Why one mapping matched, including a mapping the head table dropped.
fn selection_reason(entry: &Compiled<'_>) -> String {
    if entry.removed_in_head {
        format!(
            "mapping {} (declared at the base revision only; the head table removed it)",
            entry.mapping.id
        )
    } else {
        format!("mapping {}", entry.mapping.id)
    }
}

/// Records one mapping's skills, paths and fixture labels for `path`.
fn record(
    selection: &mut BTreeMap<String, Evidence>,
    path: &str,
    mapping: &EvalPlanMapping,
    reason: &str,
) {
    for skill in &mapping.skills {
        let evidence = selection.entry(skill.clone()).or_default();
        evidence.reasons.insert(reason.to_owned());
        evidence.paths.insert(path.to_owned());
        evidence.fixtures.extend(mapping.fixtures.iter().cloned());
    }
}

/// Adds the skills of every mapping reachable through `depends-on`, naming the
/// mapping that pulled them in so a reviewer can follow the reason.
fn apply_dependencies(
    compiled: &[Compiled<'_>],
    triggered: &BTreeMap<usize, BTreeSet<String>>,
    selection: &mut BTreeMap<String, Evidence>,
) {
    let mut reported: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (origin, origin_paths) in triggered {
        for index in closure(compiled, *origin) {
            if !reported.insert((*origin, index)) {
                continue;
            }
            let entry = &compiled[index];
            let reason = format!("dependency of {}", compiled[*origin].mapping.id);
            for skill in &entry.mapping.skills {
                let evidence = selection.entry(skill.clone()).or_default();
                evidence.reasons.insert(reason.clone());
                evidence.paths.extend(origin_paths.iter().cloned());
                evidence
                    .fixtures
                    .extend(entry.mapping.fixtures.iter().cloned());
            }
        }
    }
}

/// Indices of every mapping reachable from `origin` through `depends-on`.
///
/// The table is validated acyclic before this runs, so the walk terminates; the
/// visited set stays anyway, because a duplicate dependency is not a cycle but
/// must not be visited twice.
fn closure(compiled: &[Compiled<'_>], origin: usize) -> BTreeSet<usize> {
    let mut reachable: BTreeSet<usize> = BTreeSet::new();
    let mut queue: Vec<usize> = compiled[origin]
        .mapping
        .depends_on
        .iter()
        .filter_map(|dependency| {
            compiled
                .iter()
                .position(|entry| entry.mapping.id == *dependency)
        })
        .collect();
    while let Some(index) = queue.pop() {
        if !reachable.insert(index) {
            continue;
        }
        for dependency in &compiled[index].mapping.depends_on {
            if let Some(next) = compiled
                .iter()
                .position(|entry| entry.mapping.id == *dependency)
            {
                if !reachable.contains(&next) {
                    queue.push(next);
                }
            }
        }
    }
    reachable
}

/// Compiles the head table plus any base-only mapping, so a pull request that
/// deletes a mapping cannot delete the coverage it implied.
pub(super) fn compile<'a>(
    head: &'a EvalPlanConfig,
    base: Option<&'a EvalPlanConfig>,
) -> Vec<Compiled<'a>> {
    let mut compiled: Vec<Compiled<'a>> = head
        .mappings
        .iter()
        .map(|mapping| Compiled {
            mapping,
            matchers: matchers(&mapping.paths),
            removed_in_head: false,
        })
        .collect();
    if let Some(base) = base {
        for mapping in &base.mappings {
            if head.mappings.iter().any(|known| known.id == mapping.id) {
                continue;
            }
            compiled.push(Compiled {
                mapping,
                matchers: matchers(&mapping.paths),
                removed_in_head: true,
            });
        }
    }
    compiled
}

/// Compiled matchers for one mapping's globs; an invalid glob matches nothing
/// (validation rejected it earlier, and a silent widening is the safe side).
fn matchers(patterns: &[String]) -> Vec<GlobMatcher> {
    patterns
        .iter()
        .filter_map(|pattern| {
            GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .ok()
                .map(|glob| glob.compile_matcher())
        })
        .collect()
}

/// Normalizes a repository-relative path to `/` separators.
///
/// Git reports `/` on every host, but a caller-supplied or Windows-style path
/// would otherwise never match a declared mapping.
#[must_use]
pub(super) fn normalize_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    normalized
        .strip_prefix("./")
        .unwrap_or(&normalized)
        .to_owned()
}

/// The skill a path belongs to, when it lives inside a discovered skill.
fn skill_directory_owner<'a>(path: &str, skills: &'a [String]) -> Option<&'a str> {
    let rest = path.strip_prefix(".agents/skills/")?;
    let (name, remainder) = rest.split_once('/')?;
    if remainder.is_empty() {
        return None;
    }
    skills
        .iter()
        .find(|skill| skill.as_str() == name)
        .map(String::as_str)
}

/// Whether a path is documentation: a Markdown file anywhere in the repository.
fn is_documentation(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".md")
}

/// Whether a path is the configuration file the plan reads.
///
/// A table edit is neither bounded by nor a reason to widen the plan: the base
/// and head tables are both applied, so a removal that drops coverage still
/// selects the skill the base table named.
fn is_policy_path(path: &str) -> bool {
    path == POLICY_FILE
}
