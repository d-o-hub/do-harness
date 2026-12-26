//! `skills docs --fix`: rebuild the catalog table from the skill tree.
//!
//! Kept apart from the check it repairs: the check reads three sources and
//! reports findings, while this writer owns exactly one artifact and one
//! portable, idempotent rewrite. Purposes are judgement, so a kept row keeps
//! its stated purpose and a new row carries an empty cell for the author to
//! fill; names are mechanical, so the row set comes from the tree.

use std::collections::BTreeMap;
use std::path::Path;

use super::docs::{DocsError, SKILLS_DOC, canonical_skills};

/// The heading that opens the catalog table.
const TABLE_HEADER: &str = "| Skill | Purpose |";

/// The table's separator row.
const TABLE_SEPARATOR: &str = "|-------|---------|";

/// Rebuilds the catalog table from the tree, preserving stated purposes.
pub(super) fn fix_table(root: &Path) -> Result<bool, DocsError> {
    let names: Vec<String> = canonical_skills(root)?
        .into_iter()
        .map(|skill| skill.name)
        .collect();
    let path = root.join(SKILLS_DOC);
    let body = std::fs::read_to_string(&path)
        .map_err(|error| DocsError::Usage(format!("cannot read {SKILLS_DOC}: {error}")))?;
    let purposes = documented_purposes(&body);
    let rebuilt = rewrite_table(&body, &names, &purposes);
    if rebuilt == body {
        return Ok(false);
    }
    std::fs::write(&path, &rebuilt)
        .map_err(|error| DocsError::Usage(format!("cannot write {SKILLS_DOC}: {error}")))?;
    Ok(true)
}

/// The purpose cell of every documented row, keyed by skill name.
fn documented_purposes(guide: &str) -> BTreeMap<String, String> {
    let mut purposes = BTreeMap::new();
    for line in guide.lines() {
        let Some(rest) = line.strip_prefix("| `") else {
            continue;
        };
        let Some(name_end) = rest.find('`') else {
            continue;
        };
        let name = &rest[..name_end];
        let tail = rest[name_end + 1..].trim_start();
        let Some(tail) = tail.strip_prefix('|') else {
            continue;
        };
        let purpose = tail.trim().trim_end_matches('|').trim();
        purposes.insert(name.to_owned(), purpose.to_owned());
    }
    purposes
}

/// Replaces the catalog table with one row per canonical skill.
fn rewrite_table(guide: &str, names: &[String], purposes: &BTreeMap<String, String>) -> String {
    let mut table = String::new();
    table.push_str(TABLE_HEADER);
    table.push('\n');
    table.push_str(TABLE_SEPARATOR);
    table.push('\n');
    for name in names {
        let purpose = purposes.get(name).map_or("", String::as_str);
        let row = format!("| `{name}` | {purpose} |\n");
        table.push_str(&row);
    }

    let mut rewritten = String::new();
    let mut replaced = false;
    let mut skipping = false;
    for line in guide.lines() {
        if line == TABLE_HEADER {
            rewritten.push_str(&table);
            replaced = true;
            skipping = true;
            continue;
        }
        if skipping {
            if line.starts_with('|') {
                continue;
            }
            skipping = false;
        }
        rewritten.push_str(line);
        rewritten.push('\n');
    }
    if !replaced {
        rewritten.push('\n');
        rewritten.push_str(&table);
    }
    rewritten
}
