//! Deterministic PR analysis for the `pr-triage` skill.
//!
//! Reads only the repository and the `gh` CLI; the sole write is a
//! best-effort review cache under the repository git directory.

pub mod agent_view;
pub use agent_view::ReviewView;

pub mod ancestry;
pub mod approve_runs;
pub mod author_policy;
pub mod cache;
pub mod checks;
pub mod checks_policy;
pub mod command;
pub mod conversations;
pub mod diff;
pub mod explain;
pub mod fetch;
pub mod findings;
pub mod gh;
pub mod lcov;
pub mod loop_fetch;
pub mod no_effect;
pub mod policy;
pub mod policy_source;
pub mod proof;
pub mod readiness;
pub mod review;
pub mod rules;
pub mod sweep;
pub mod update_base;
pub mod waiver_classify;
pub mod waiver_comment;
pub mod waiver_render;
pub mod waiver_scan;
pub mod waiver_text;
pub mod waivers;

#[cfg(test)]
mod diff_tests;

#[cfg(test)]
mod rules_tests;

#[cfg(test)]
mod lcov_tests;

#[cfg(test)]
mod proof_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod waiver_scan_tests;

#[cfg(test)]
mod waivers_tests;
