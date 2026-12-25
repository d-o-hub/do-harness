//! Relative Markdown links in skill entry points.
//!
//! `docs/contracts.toml` classifies `.agents/skills/**` as fixture, so the
//! maintained-document link gate never reads a skill body — a deliberate
//! choice for inventory and packaging that left skill entry points
//! unmeasured, and a skill that pointed `../../docs/cli.md` at
//! `.agents/docs/cli.md` passed every gate (#945). This rule closes that gap
//! without reclassifying the tree: it walks the cataloged
//! `.agents/skills/*/SKILL.md` entry points only, and `references/**` bodies
//! stay unread.
//!
//! Resolution is [`crate::docs_links::target`]'s, the same code the maintained
//! gate uses, over [`crate::docs_links::markdown`]'s parser, so a fenced
//! example contributes no link and the two gates cannot disagree about where a
//! destination leads. A destination that leaves the checkout is reported from
//! the path alone and never resolved against a file outside the repository.

use std::path::Path;

use crate::docs_links::markdown;
use crate::docs_links::target;

/// Reports every relative link in `entry_points` that does not resolve.
///
/// Each entry is a repository-relative `SKILL.md` path, as the catalog reports
/// it. The message names the source path, its line, and the target, so the
/// correction is mechanical: `FAIL: <source>:<line>: …`.
pub fn check(root: &Path, entry_points: &[String]) -> Vec<String> {
    let mut findings = Vec::new();
    for source in entry_points {
        let Ok(text) = std::fs::read_to_string(root.join(source)) else {
            findings.push(format!("{source}:1: cannot read the skill entry point"));
            continue;
        };
        let parsed = markdown::parse(&text);
        let base = target::parent(source);
        for link in &parsed.links {
            check_link(root, source, &base, link, &mut findings);
        }
    }
    findings
}

/// Checks one link of one entry point against the checkout.
fn check_link(
    root: &Path,
    source: &str,
    base: &str,
    link: &markdown::ParsedLink,
    findings: &mut Vec<String>,
) {
    if target::is_external(&link.raw_url) {
        return;
    }
    let (path, _fragment) = target::split_target(&link.raw_url);
    if path.is_empty() {
        return;
    }
    let resolved = target::normalize_join(base, &path);
    if !target::stays_inside(root, &resolved) {
        findings.push(format!(
            "{source}:{}: link target '{path}' escapes the repository root",
            link.line
        ));
        return;
    }
    if !root.join(&resolved).exists() {
        findings.push(format!(
            "{source}:{}: broken link target '{path}' (file not found: {resolved})",
            link.line
        ));
    }
}

#[cfg(test)]
#[path = "entry_links_tests.rs"]
mod entry_links_tests;
