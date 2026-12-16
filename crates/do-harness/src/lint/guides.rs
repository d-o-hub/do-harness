//! Guide discovery and skill-reference extraction.
//!
//! The walk and the three reference spellings a guide may use live here, so the
//! verdict logic in [`super`] stays readable.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::Diagnostic;

/// Every `AGENTS.md` under the root, skipping vendored and state trees.
pub(super) fn guides(root: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    collect_guides(root, &mut found)?;
    found.sort();
    Ok(found)
}

fn collect_guides(dir: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    const SKIP: [&str; 5] = ["target", ".git", "vendor", "node_modules", ".do-harness"];
    if dir != dir.parent().unwrap_or(dir) {
        let name = dir
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if SKIP.contains(&name) {
            return Ok(());
        }
    }
    let agents = dir.join("AGENTS.md");
    if agents.is_file() {
        found.push(agents);
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && !path.is_symlink() {
            collect_guides(&path, found)?;
        }
    }
    Ok(())
}

/// The directory every skill reference resolves inside.
pub(super) const SKILLS_ROOT: &str = ".agents/skills";

/// Whether a reference is a glob pattern rather than a literal path.
///
/// A guide that describes the layout (`.../skills/*/SKILL.md`) makes a claim
/// about files, not about a path that must exist literally; testing the pattern
/// as a path reported every such guide as broken (#782).
fn is_glob(pattern: &str) -> bool {
    pattern.contains(glob_character)
}

/// The characters a guide may use to describe a tree shape.
fn glob_character(character: char) -> bool {
    matches!(character, '*' | '?' | '[' | ']' | '{' | '}')
}

/// Whether `pattern` matches at least one file under `root`.
///
/// The walk starts at the pattern's literal prefix, so expanding a glob cannot
/// make the lint read the whole tree, and it is bounded so a pathological guide
/// cannot stall the command. An empty expansion is *not* an exemption: the guide
/// claimed a shape exists, so nothing matching is a broken reference.
fn glob_matches_any(root: &Path, pattern: &str) -> bool {
    const MAX_VISITS: usize = 20_000;
    let Ok(glob) = globset::GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
    else {
        return false;
    };
    let matcher = glob.compile_matcher();
    let prefix = pattern.split(glob_character).next().unwrap_or_default();
    let base = prefix
        .rsplit_once('/')
        .map_or(Path::new("."), |(dir, _)| Path::new(dir));
    let mut visits = 0usize;
    let mut pending = vec![root.join(base)];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visits += 1;
            if visits > MAX_VISITS {
                return false;
            }
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let relative = path.strip_prefix(root).unwrap_or(&path);
            if matcher.is_match(relative) {
                return true;
            }
        }
    }
    false
}

/// Reports skill references whose target does not exist.
///
/// Three spellings are recognised: a markdown link to `.agents/skills/<name>`
/// (with or without `SKILL.md`), a glob pattern over that tree, and the
/// `skill://<name>` URI the runtime uses. A reference to a skill directory must
/// carry `SKILL.md`, but the canonical root itself is a container, not a skill:
/// it is valid whenever it holds at least one skill contract (#782).
pub(super) fn broken_skill_references(
    text: &str,
    root: &Path,
    relative: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (index, line) in text.lines().enumerate() {
        let line_no = index + 1;
        for reference in skill_references(line) {
            let reference = reference.trim_end_matches('/');
            if is_glob(reference) {
                if !glob_matches_any(root, reference) {
                    diagnostics.push(Diagnostic::error(
                        "broken-skill-reference",
                        relative,
                        line_no,
                        format!("references the glob {reference}, which matches no file"),
                    ));
                }
                continue;
            }
            let target = root.join(reference);
            if reference == SKILLS_ROOT {
                if !glob_matches_any(root, &format!("{SKILLS_ROOT}/*/SKILL.md")) {
                    diagnostics.push(Diagnostic::error(
                        "skill-without-contract",
                        relative,
                        line_no,
                        format!("{reference} holds no <skill>/SKILL.md"),
                    ));
                }
                continue;
            }
            if !target.exists() {
                diagnostics.push(Diagnostic::error(
                    "broken-skill-reference",
                    relative,
                    line_no,
                    format!("references {reference}, which does not exist"),
                ));
            } else if target.is_dir() && !target.join("SKILL.md").is_file() {
                diagnostics.push(Diagnostic::error(
                    "skill-without-contract",
                    relative,
                    line_no,
                    format!("{reference} has no SKILL.md"),
                ));
            }
        }
    }
}

/// Extracts `.agents/skills/...` paths and `skill://<name>` URIs from a line.
pub(super) fn skill_references(line: &str) -> Vec<String> {
    let mut references = Vec::new();
    for token in line
        .split(|character: char| character.is_whitespace() || "()[]`'\"<>|,".contains(character))
    {
        if let Some(name) = token.strip_prefix("skill://") {
            let name = name.trim_end_matches('/');
            if !name.is_empty() {
                references.push(format!(".agents/skills/{name}/SKILL.md"));
            }
            continue;
        }
        let trimmed = token.trim_end_matches(['.', ';', ':']);
        if trimmed.starts_with(".agents/skills/") && !references.iter().any(|r| r == trimmed) {
            references.push(trimmed.to_owned());
        }
    }
    references
}
