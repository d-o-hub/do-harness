//! The `[guides]` table: the instruction payload `do-harness lint` measures.
//!
//! An agent loads its project instructions into a context window with a hard
//! size limit, and a line count hides that limit: a guide can look reasonable
//! and still push the section an adopter cares about past the cutoff. The
//! client that enforces a budget was never the harness's business; what the
//! harness owns is measuring the payload in the unit the client limits, so a
//! repository can declare its budget once and have `lint` enforce it.
//!
//! Absent means no budget: the lint still reports the measurement, and no
//! diagnostic fires. That keeps every existing adopter green — a budget is a
//! contract a repository opts into, not one the harness imposes.

use serde::{Deserialize, Serialize};

/// Declared budget for one directory's composed instruction payload.
///
/// The payload is every `AGENTS.md` an agent reads for a directory — its own
/// and each ancestor's — joined the way a client concatenates them. Measuring
/// one file in isolation understates what an agent actually loads for a nested
/// guide, which is the failure this table exists to catch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GuidesConfig {
    /// Maximum UTF-8 bytes of the composed payload, separators included.
    ///
    /// `0` is rejected at validation: a zero-byte budget would forbid every
    /// guide, so it is a configuration mistake rather than a strict policy.
    #[serde(
        default,
        rename = "budget-bytes",
        skip_serializing_if = "Option::is_none"
    )]
    pub budget_bytes: Option<usize>,
    /// Globs, relative to the workspace root, whose guides are payload roots.
    ///
    /// A scaffolded guide is an artifact this repository *ships*, not guidance an
    /// agent reads beside the root one: copying it into an adopter's tree is what
    /// makes it load. Charging it for its ancestors measured a payload no agent
    /// ever assembles, so an excluded guide starts its own payload and neither
    /// inherits nor contributes to a chain. It is still linted for broken
    /// references and duplicated instructions, because those defects ship too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
}

impl GuidesConfig {
    /// Whether the table declares nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.budget_bytes.is_none() && self.exclude.is_empty()
    }
}
