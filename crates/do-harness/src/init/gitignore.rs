//! `.gitignore` entry management for `do-harness init`.
//!
//! Split from `detect.rs` to keep the module under the repository line ceiling.

use std::path::Path;

use super::Language;

/// `.gitignore` entries the harness needs; appended, never clobbered.
pub const GITIGNORE_ENTRIES: &str = ".do-harness/\n.agents/events/\n";
pub const GITIGNORE_RUST_ENTRIES: &str = "/target\n/lcov.info\n";

#[must_use]
pub fn gitignore_entries(language: Language) -> String {
    let mut entries = GITIGNORE_ENTRIES.to_owned();
    if language == Language::Rust {
        entries.push_str(GITIGNORE_RUST_ENTRIES);
    }
    entries
}

/// Appends the harness `.gitignore` entries when missing; creates the file
/// when it does not exist yet. In `dry_run` mode the plan is reported without
/// touching the filesystem.
pub fn append_gitignore(
    root: &Path,
    language: Language,
    dry_run: bool,
    written: &mut Vec<String>,
    skipped: &mut Vec<String>,
) -> anyhow::Result<()> {
    use anyhow::Context as _;
    let entries = gitignore_entries(language);
    let path = root.join(".gitignore");
    let Ok(existing) = std::fs::read_to_string(&path) else {
        if !dry_run {
            std::fs::write(&path, &entries)
                .with_context(|| format!("failed to write {}", path.display()))?;
        }
        written.push(".gitignore".to_owned());
        return Ok(());
    };
    let existing_lines: std::collections::HashSet<&str> = existing.lines().collect();
    let missing: Vec<&str> = entries
        .lines()
        .filter(|line| !line.is_empty() && !existing_lines.contains(line))
        .collect();
    if missing.is_empty() {
        skipped.push(".gitignore".to_owned());
        return Ok(());
    }
    if !dry_run {
        let mut updated = existing;
        if !updated.ends_with('\n') {
            updated.push('\n');
        }
        for entry in &missing {
            updated.push_str(entry);
            updated.push('\n');
        }
        std::fs::write(&path, updated)
            .with_context(|| format!("failed to write {}", path.display()))?;
    }
    written.push(".gitignore".to_owned());
    Ok(())
}
