//! Without-skill baseline measurement and assertion-based Skill Lift.
//!
//! The baseline is the same task without the guidance payload, so the
//! subtraction answers one question: does the guidance change the outcome. Both
//! executors are supported (the deterministic walkthrough and an external
//! agent), and the per-case baseline outcomes are retained for the task-level
//! report instead of being reduced to a sum (#807).

use std::path::Path;

use anyhow::Result;

use super::agent::{AgentSpec, Fixture, check_skill_agent};
use super::fixture::input_policy;
use super::grading::{GradeOutcome, LiftState, SkillReport, load_evals};
use super::trials::{BaselineTrials, check_skill_without_trials};

/// Runs the without-skill baseline for one skill and folds it into `report`.
///
/// # Errors
///
/// Propagates a fixture that cannot be reloaded or a declared input set that no
/// longer resolves; a baseline run that fails is reported in `report` instead,
/// as [`LiftState::Invalid`].
pub(super) async fn measure(
    root: &Path,
    entry: &Path,
    name: &str,
    agent_spec: Option<&AgentSpec>,
    trials: usize,
    report: &mut SkillReport,
) -> Result<()> {
    // Each trial strips its own fresh sandbox, on both executors. A sandbox that
    // re-created the guidance it was stripped of (e.g. `do-harness init`
    // re-scaffolding SKILL.md, or an agent writing the file back) grades a copy
    // of the guidance, which makes the whole baseline unusable, not just that
    // trial: the arm reports where it was contaminated and the lift is
    // suppressed rather than averaged.
    let baseline = if let Some(spec) = agent_spec {
        match load_evals(entry).await? {
            Some(evals) => {
                // The same fixture, so the same declaration: the baseline is the
                // identical task without the guidance, never a task with a
                // different readable input set.
                let inputs = input_policy(root, &evals)?;
                let fixture = Fixture {
                    real_root: root,
                    skill_dir: entry,
                    name,
                    evals: &evals,
                    inputs: &inputs,
                };
                check_skill_agent(&fixture, spec, true, trials).await
            }
            None => Err(anyhow::anyhow!("evals vanished for '{name}'")),
        }
    } else {
        check_skill_without_trials(root, entry, name, trials).await
    };
    match baseline {
        Ok(BaselineTrials {
            outcome,
            counts,
            contaminated_at,
        }) => {
            let GradeOutcome {
                graded,
                passed,
                pass_rate,
                dims,
                cases,
                ..
            } = outcome;
            report.without_trials = counts;
            report.without_graded = graded;
            report.without_passed = passed;
            report.without_pass_rate = pass_rate;
            report.without_cases = cases;
            if let Some(locus) = contaminated_at {
                eprintln!(
                    "warning: skill '{name}' baseline regenerated its guidance \
                     at {locus} (SKILL.md/references reappeared during the \
                     without-skill run); lift is not measurable and is reported as n/a"
                );
                report.lift_contaminated = true;
                report.lift_state = LiftState::Contaminated;
                report.lift_reason = Some(format!(
                    "without-skill baseline regenerated its guidance at {locus}"
                ));
                return Ok(());
            }
            if let (Some(with), Some(without)) = (report.pass_rate, pass_rate) {
                report.lift = Some(with - without);
                report.lift_state = LiftState::Measured;
            } else {
                report.lift_reason = Some(if graded == 0 {
                    "without-skill baseline graded zero assertions".to_owned()
                } else {
                    "without-skill baseline pass rate unavailable".to_owned()
                });
            }
            let without_by_dim: std::collections::HashMap<_, _> =
                dims.into_iter().map(|d| (d.dim, d.passed)).collect();
            // A dimension missing from the baseline graded nothing there, so its
            // baseline stays unmeasured (None).
            for dim in &mut report.dims {
                dim.without_passed = without_by_dim.get(&dim.dim).copied();
            }
        }
        Err(err) => {
            eprintln!("warning: without-skill baseline for '{name}' failed: {err:#}");
            report.lift_state = LiftState::Invalid;
            report.lift_reason = Some(format!("without-skill baseline failed: {err:#}"));
        }
    }
    Ok(())
}
