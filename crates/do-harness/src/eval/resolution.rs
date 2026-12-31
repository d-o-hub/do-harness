//! Skill resolution with stable logical identity (#895).
//!
//! Discovery historically derived a skill's identity from its checkout
//! directory name under `.agents/skills`. A product skill that lives at the
//! repository root — the layout root-level writing skills use — was invisible
//! to that discovery, and a temporary checkout name leaked into the identity
//! of every baseline and report keyed by it.
//!
//! Resolution now happens once, up front, and produces a [`ResolvedSkill`]
//! carrying a stable logical identifier taken from validated frontmatter. The
//! same resolved path feeds listing, hashing, grading, and baseline keys, so
//! renaming a temporary checkout cannot change a skill's identity, and a
//! product skill at the root can never collide with a same-named tooling skill
//! under `.agents/skills`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub(super) use super::opts::RootSelection;

fn usage_error(message: String) -> anyhow::Error {
    anyhow::Error::from(crate::exit::UsageError::msg(message))
}

/// Where a skill was discovered from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SkillOrigin {
    /// A tooling skill under `.agents/skills/<name>/`.
    Nested,
    /// A product skill at the repository root (`<root>/SKILL.md`).
    Root,
}

impl SkillOrigin {
    /// Wire name used in reports and JSON output.
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Nested => "nested",
            Self::Root => "root",
        }
    }
}

/// One skill resolved for evaluation: its directory, stable identity, and origin.
#[derive(Debug, Clone)]
pub(super) struct ResolvedSkill {
    /// Directory containing `SKILL.md` (and `evals/`, `references/`).
    pub(super) dir: PathBuf,
    /// Stable logical identifier from validated frontmatter `name`.
    pub(super) name: String,
    /// Directory name under `.agents/skills` (for nested skills); used as a
    /// fallback filter key for backward compatibility with `--skill`.
    pub(super) dir_name: Option<String>,
    /// Where this skill was discovered from.
    pub(super) origin: SkillOrigin,
}

/// Resolves the skills to evaluate under `root`.
///
/// Nested discovery is unchanged from the historical behavior: immediate
/// children of `.agents/skills` containing a `SKILL.md`, sorted by path. Root
/// selection is opt-in; when active, the root `SKILL.md`'s frontmatter `name`
/// provides the stable identity and the repository root itself is the skill
/// directory.
///
/// # Errors
///
/// Returns an error when the skills root cannot be read, a selected skill's
/// frontmatter is missing or invalid, or a name collision is detected between
/// a root skill and a nested skill.
pub(super) fn resolve_skills(
    root: &Path,
    selection: RootSelection,
    only: Option<&str>,
) -> Result<Vec<ResolvedSkill>> {
    resolve_skills_inner(root, selection, only, false)
}

/// Lenient variant for revision comparison: a missing `.agents/skills` directory
/// yields an empty list rather than an error, because a skill that existed in
/// one revision but not the other is a valid comparison result (#884).
pub(super) fn resolve_skills_lenient(
    root: &Path,
    selection: RootSelection,
    only: Option<&str>,
) -> Result<Vec<ResolvedSkill>> {
    resolve_skills_inner(root, selection, only, true)
}

fn resolve_skills_inner(
    root: &Path,
    selection: RootSelection,
    only: Option<&str>,
    lenient: bool,
) -> Result<Vec<ResolvedSkill>> {
    let skills_root = root.join(".agents/skills");
    let mut resolved = Vec::new();

    // Root-level product skill.
    if selection != RootSelection::NestedOnly {
        let root_skill = root.join("SKILL.md");
        if root_skill.is_file() {
            let name = stable_identity(&root_skill).map_err(|err| {
                usage_error(format!("root SKILL.md has no stable identity: {err:#}"))
            })?;
            resolved.push(ResolvedSkill {
                dir: root.to_path_buf(),
                name,
                dir_name: None,
                origin: SkillOrigin::Root,
            });
        } else if selection == RootSelection::RootOnly {
            return Err(usage_error(format!(
                "root skill selection was requested but '{}/SKILL.md' is missing; \
                 a product skill at the repository root needs a SKILL.md with valid frontmatter",
                root.display()
            )));
        }
    }

    // Nested tooling skills (skip when RootOnly). A missing skills root is an
    // error, not an empty inventory: the caller asked to evaluate skills and
    // the directory that would hold them cannot be read. The lenient variant
    // (used by revision comparison) treats it as empty instead.
    if selection != RootSelection::RootOnly {
        if skills_root.is_dir() {
            for dir in super::orchestrator::discover_skills(&skills_root)? {
                let dir_name = dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .with_context(|| format!("invalid skill directory name: {}", dir.display()))?
                    .to_owned();
                // Stable identity from frontmatter when available; fall back to
                // the directory name for legacy skills without a `name` key.
                let skill_md = dir.join("SKILL.md");
                let name = stable_identity(&skill_md).unwrap_or_else(|_| dir_name.clone());
                resolved.push(ResolvedSkill {
                    dir,
                    name,
                    dir_name: Some(dir_name),
                    origin: SkillOrigin::Nested,
                });
            }
        } else if resolved.is_empty() && !lenient && only.is_none() {
            // Only fail when no root skill was found either — a repository that
            // has a root product skill but no .agents/skills is valid under
            // root selection. A named `--skill` lookup reports the missing
            // skill below, matching the historical error for an unknown name.
            return Err(usage_error(format!(
                "cannot read skill directory '{}': no such directory",
                skills_root.display()
            )));
        }
    }

    // Detect name collisions between root and nested skills.
    let mut seen: std::collections::BTreeMap<&str, SkillOrigin> = std::collections::BTreeMap::new();
    for skill in &resolved {
        if let Some(previous) = seen.insert(&skill.name, skill.origin) {
            return Err(usage_error(format!(
                "skill name collision: '{}' is claimed by both a {} skill and a {} skill; \
                 rename one so reports and baselines stay unambiguous",
                skill.name,
                previous.as_str(),
                skill.origin.as_str(),
            )));
        }
    }

    // Restrict to a single named skill when requested. The filter matches
    // either the stable identity (frontmatter `name`) or the directory name,
    // so existing `--skill <dir>` invocations keep working for nested skills
    // whose frontmatter name differs from their directory.
    if let Some(name) = only {
        resolved.retain(|skill| skill.name == name || skill.dir_name.as_deref() == Some(name));
        if resolved.is_empty() && !lenient {
            let scope = if selection == RootSelection::NestedOnly {
                ".agents/skills"
            } else {
                ".agents/skills or at the repository root"
            };
            return Err(usage_error(format!(
                "skill '{name}' not found under {scope}"
            )));
        }
    }

    // A product selection must never silently grade a tooling skill: when the
    // root skill exists and the caller did not name a specific skill, root
    // selection narrows to the product alone.
    if selection == RootSelection::IncludeRoot && only.is_none() {
        let has_root = resolved.iter().any(|s| s.origin == SkillOrigin::Root);
        if has_root {
            resolved.retain(|s| s.origin == SkillOrigin::Root);
        }
    }

    resolved.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(resolved)
}

/// Extracts the stable logical identity from a `SKILL.md` frontmatter block.
///
/// The identity is the frontmatter `name` field — a validated, human-meaningful
/// identifier that survives directory renames and temporary checkout paths.
///
/// # Errors
///
/// Returns an error when the file cannot be read, has no frontmatter block, or
/// the frontmatter carries no usable `name`.
pub(super) fn stable_identity(skill_md: &Path) -> Result<String> {
    let content = std::fs::read_to_string(skill_md)
        .with_context(|| format!("cannot read {}", skill_md.display()))?;
    let frontmatter = extract_frontmatter(&content).with_context(|| {
        format!(
            "{} has no frontmatter block; a stable identity needs a `name` field",
            skill_md.display()
        )
    })?;
    parse_name(&frontmatter).with_context(|| {
        format!(
            "{} frontmatter carries no usable `name`; add one so the skill's identity is stable",
            skill_md.display()
        )
    })
}

/// Extracts the YAML frontmatter block between `---` delimiters.
fn extract_frontmatter(content: &str) -> Option<String> {
    let mut lines = content.lines();
    // Opening delimiter must be the first line.
    if lines.next()? != "---" {
        return None;
    }
    let mut block = String::new();
    for line in lines {
        if line == "---" {
            return Some(block);
        }
        block.push_str(line);
        block.push('\n');
    }
    None
}

/// Parses the `name` field out of a frontmatter block.
///
/// This is a deliberately minimal parser: the catalog's structure gate already
/// validates full frontmatter, and identity extraction only needs the one field.
fn parse_name(frontmatter: &str) -> Option<String> {
    for line in frontmatter.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("name:") {
            let value = rest.trim().trim_matches(['"', '\'']);
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}
