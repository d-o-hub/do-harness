//! The optional `[eval-plan]` table: which evals a path change affects.
//!
//! `do-harness eval --plan` answers one question a pull request raises: which
//! skills' evals cover what this change touched? The answer is repository
//! knowledge — a shared helper under `src/eval/` affects the eval suite, a
//! release script does not — so it is declared here rather than guessed from
//! skill directories. Selecting by skill directory alone misses exactly the
//! shared-dependency change that regresses several skills at once (#883).
//!
//! The table is optional and defaulted: a config without it parses exactly as
//! before, and `--plan` then reports every code change as unscoped and widens
//! to the full suite instead of claiming nothing needs to run.

use std::collections::BTreeSet;

use anyhow::{Result, bail};
use globset::GlobBuilder;
use serde::{Deserialize, Serialize};

/// Schema version of the `[eval-plan]` table this binary understands.
///
/// A newer declared version fails closed: the binary cannot know what a key it
/// has never seen means, and silently ignoring it would under-select evals.
pub const EVAL_PLAN_SCHEMA_VERSION: u32 = 1;

/// Declared mappings from changed paths to the skills they affect.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvalPlanConfig {
    /// Declared table version; required as soon as a mapping exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// One entry per group of paths and the skills that grade their behavior.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mappings: Vec<EvalPlanMapping>,
}

/// One group of repository paths and the skills whose evals it affects.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvalPlanMapping {
    /// Stable identifier, unique across the table, used in reports and
    /// `depends-on` references.
    pub id: String,
    /// Repository-relative globs (`/`-separated) this mapping covers.
    pub paths: Vec<String>,
    /// Skill directory names under `.agents/skills` this mapping selects.
    pub skills: Vec<String>,
    /// Fixture-set labels the selected skills grade, when a repository names
    /// them; reported verbatim so a reviewer sees which cases are implicated.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixtures: Vec<String>,
    /// Other mapping ids whose skills this mapping also implicates.
    #[serde(default, rename = "depends-on", skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
}

impl EvalPlanConfig {
    /// Whether the table declares nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.version.is_none() && self.mappings.is_empty()
    }

    /// Rejects an unversioned, duplicated, dangling or cyclic table.
    ///
    /// Pure: it needs no workspace, so the same rules run while parsing
    /// `do-harness.toml` and while re-validating a base revision's policy. A
    /// repository that names a skill that does not exist is checked separately,
    /// where skill discovery is available.
    ///
    /// # Errors
    ///
    /// Returns the first structural defect with the mapping id that caused it.
    pub(crate) fn validate(&self) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        let Some(version) = self.version else {
            bail!(
                "[eval-plan] declares mappings but no `version`; add version = {EVAL_PLAN_SCHEMA_VERSION}"
            );
        };
        if version != EVAL_PLAN_SCHEMA_VERSION {
            bail!(
                "[eval-plan] declares version {version}, but this binary understands version {EVAL_PLAN_SCHEMA_VERSION}: upgrade do-harness or downgrade the table"
            );
        }
        if self.mappings.is_empty() {
            bail!(
                "[eval-plan] version {version} declares no [[eval-plan.mappings]] entry: a table that maps nothing would report every change unscoped"
            );
        }
        let mut ids: BTreeSet<&str> = BTreeSet::new();
        for mapping in &self.mappings {
            mapping.validate()?;
            if !ids.insert(mapping.id.as_str()) {
                bail!(
                    "[eval-plan] mapping id '{}' is declared more than once; ids must be unique",
                    mapping.id
                );
            }
        }
        for mapping in &self.mappings {
            for dependency in &mapping.depends_on {
                if mapping.id == *dependency {
                    bail!(
                        "[eval-plan] mapping '{}' depends on itself; a mapping cannot be its own dependency",
                        mapping.id
                    );
                }
                if !ids.contains(dependency.as_str()) {
                    bail!(
                        "[eval-plan] mapping '{}' depends on '{}', which no mapping declares",
                        mapping.id,
                        dependency
                    );
                }
            }
        }
        self.reject_cycles()
    }

    /// Kahn's algorithm over `depends-on`: whatever cannot be resolved is in a
    /// cycle, and naming the whole residual set is what makes the defect
    /// actionable without a stack trace per node.
    fn reject_cycles(&self) -> Result<()> {
        let mut resolved: BTreeSet<&str> = BTreeSet::new();
        loop {
            let mut progressed = false;
            for mapping in &self.mappings {
                if resolved.contains(mapping.id.as_str()) {
                    continue;
                }
                if mapping
                    .depends_on
                    .iter()
                    .all(|dependency| resolved.contains(dependency.as_str()))
                {
                    resolved.insert(mapping.id.as_str());
                    progressed = true;
                }
            }
            if !progressed {
                break;
            }
        }
        if resolved.len() == self.mappings.len() {
            return Ok(());
        }
        let mut unresolved: Vec<&str> = self
            .mappings
            .iter()
            .map(|mapping| mapping.id.as_str())
            .filter(|id| !resolved.contains(id))
            .collect();
        unresolved.sort_unstable();
        bail!(
            "[eval-plan] `depends-on` cycle among mappings: {}; break the cycle so the plan can select every affected skill",
            unresolved.join(", ")
        );
    }
}

impl EvalPlanMapping {
    /// Rejects an empty id, path list, skill list, or an uncompilable glob.
    fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            bail!("[eval-plan] a mapping declares an empty `id`");
        }
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        {
            bail!(
                "[eval-plan] mapping id '{}' must use lowercase letters, digits, '-' or '_' so it is copy-pasteable into `depends-on`",
                self.id
            );
        }
        if self.paths.is_empty() {
            bail!(
                "[eval-plan] mapping '{}' declares no `paths`; a mapping that covers nothing can never be selected",
                self.id
            );
        }
        for pattern in &self.paths {
            if pattern.trim().is_empty() {
                bail!(
                    "[eval-plan] mapping '{}' declares an empty path glob",
                    self.id
                );
            }
            if GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .is_err()
            {
                bail!(
                    "[eval-plan] mapping '{}' declares an invalid path glob '{pattern}'",
                    self.id
                );
            }
        }
        if self.skills.is_empty() {
            bail!(
                "[eval-plan] mapping '{}' declares no `skills`; name at least one skill so a match selects something",
                self.id
            );
        }
        for skill in &self.skills {
            if skill.trim().is_empty() {
                bail!(
                    "[eval-plan] mapping '{}' declares an empty skill name",
                    self.id
                );
            }
        }
        for fixture in &self.fixtures {
            if fixture.trim().is_empty() {
                bail!(
                    "[eval-plan] mapping '{}' declares an empty fixture-set name",
                    self.id
                );
            }
        }
        Ok(())
    }
}
