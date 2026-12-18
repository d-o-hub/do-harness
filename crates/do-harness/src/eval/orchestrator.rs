//! Orchestrates a full `do-harness eval` run.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use do_harness_types::EvalMode;

use crate::report::Format;

use super::EvalOpts;
use super::agent::{AgentSpec, check_skill_agent};
use super::bless::bless_skill;
use super::fixture::{AgentMode, fixture_diagnostics};
use super::grading::{
    GateOutcome, LiftState, gate_and_parse, lift_floor_miss, load_evals, report_from_outcome,
    skill_words,
};
use super::trials::{BaselineTrials, check_skill_trials, check_skill_without_trials};

/// Runs the skill-eval benchmark for skills under `.agents/skills`.
#[allow(clippy::too_many_lines)]
pub async fn run_eval(root: &Path, opts: EvalOpts<'_>) -> Result<()> {
    let EvalOpts {
        skill,
        bless,
        list_skills,
        fail_fast,
        dry_run,
        format,
        approver,
        no_lift,
        agent_cmd,
        agent_timeout_secs,
        strict_fixtures,
        trials,
    } = opts;
    if trials == 0 {
        bail!(crate::exit::UsageError::msg("--trials must be at least 1"));
    }
    let skills_root = root.join(".agents/skills");
    if list_skills {
        let skills = discover_skills(&skills_root)?;
        if format == Format::Json {
            let names: Vec<_> = skills
                .iter()
                .filter_map(|s| s.file_name().and_then(|n| n.to_str()))
                .collect();
            println!("{}", serde_json::to_string(&names)?);
        } else {
            for s in &skills {
                if let Some(name) = s.file_name().and_then(|n| n.to_str()) {
                    println!("{name}");
                }
            }
        }
        return Ok(());
    }
    let approver = if bless {
        Some(crate::approver::resolve(approver, root)?)
    } else {
        None
    };

    let entries = match skill {
        Some(name) => {
            let dir = skills_root.join(name);
            if !dir.join("SKILL.md").is_file() {
                return Err(crate::exit::UsageError::msg(format!(
                    "skill '{name}' not found under .agents/skills"
                ))
                .into());
            }
            vec![dir]
        }
        None => discover_skills(&skills_root)?,
    };

    // A suite that discovered nothing would report success without evaluating a
    // single skill, so it fails before any state is created or baseline written.
    if entries.is_empty() {
        return Err(crate::exit::UsageError::msg(format!(
            "no skills discovered under '{}': a suite of zero skills is not a pass",
            skills_root.display()
        ))
        .into());
    }

    // An unreachable state database is a pre-check discovery problem, the same
    // class other persistence commands report as usage.
    let conn = do_harness_db::connect_and_migrate(root)
        .await
        .map_err(crate::exit::UsageError::wrap)?;
    let mut invalid = Vec::new();
    let mut reports_json = Vec::new();

    let mode = if agent_cmd.is_some() {
        EvalMode::Agent
    } else {
        EvalMode::Deterministic
    };
    let agent_spec = agent_cmd.map(|command| AgentSpec {
        command: command.to_owned(),
        timeout: Duration::from_secs(agent_timeout_secs.max(1)),
    });

    for entry in entries {
        let name = entry
            .file_name()
            .and_then(|name| name.to_str())
            .with_context(|| format!("invalid skill directory name: {}", entry.display()))?
            .to_owned();

        let hashes = crate::eval_integrity::grader_hashes(&skills_root.join(&name))
            .await
            .context(format!("failed to hash graders for skill '{name}'"))?;
        let baseline = do_harness_db::get_grader_baseline(&conn, &name).await?;
        if let Some(baseline) = &baseline {
            if !hashes.matches_baseline(baseline) {
                if bless {
                    super::diag!(
                        format,
                        "{name}: grader-DRIFT: graders changed, re-blessing under --bless"
                    );
                } else {
                    super::diag!(
                        format,
                        "{name}: grader-DRIFT: graders changed since last bless; review the diff \
                         then run `do-harness eval --bless --skill {name}`"
                    );
                    invalid.push(name.clone());
                    if fail_fast {
                        break;
                    }
                    continue;
                }
            }
        }

        if dry_run {
            super::diag!(format, "{name}: dry run, skipped evaluation");
            continue;
        }

        let gate_script = skills_root
            .join("skill-creator")
            .join("scripts")
            .join("quick_validate.py");

        let mut report = if let Some(spec) = &agent_spec {
            match gate_and_parse(&entry, &name, &gate_script).await? {
                GateOutcome::Ready { structure, evals } => {
                    let BaselineTrials {
                        outcome, counts, ..
                    } = check_skill_agent(root, &entry, &name, &evals, spec, false, trials).await?;
                    let mut report = report_from_outcome(
                        &name,
                        &structure,
                        outcome,
                        skill_words(&entry),
                        fixture_diagnostics(&evals, AgentMode::Agent),
                    );
                    report.trials = counts;
                    report
                }
                GateOutcome::Failed(report)
                | GateOutcome::NoEvals(report)
                | GateOutcome::InvalidEvals(report) => report,
            }
        } else {
            let (report, _counts) =
                check_skill_trials(root, &entry, &name, &gate_script, trials).await?;
            report
        };

        report.mode = mode;
        report.lift_state = if no_lift {
            LiftState::Disabled
        } else if report.gate_failed || report.evals_invalid || report.pass_rate.is_none() {
            LiftState::NotApplicable
        } else {
            LiftState::Missing
        };
        if !no_lift && !report.gate_failed && report.pass_rate.is_some() {
            // Each trial strips its own fresh sandbox, on both executors. A
            // sandbox that re-created the guidance it was stripped of (e.g.
            // `do-harness init` re-scaffolding SKILL.md, or an agent writing the
            // file back) grades a copy of the guidance, which makes the whole
            // baseline unusable, not just that trial: the arm reports where it
            // was contaminated and the lift is suppressed rather than averaged.
            let baseline = if let Some(spec) = &agent_spec {
                match load_evals(&entry).await? {
                    Some(evals) => {
                        check_skill_agent(root, &entry, &name, &evals, spec, true, trials).await
                    }
                    None => Err(anyhow::anyhow!("evals vanished for '{name}'")),
                }
            } else {
                check_skill_without_trials(root, &entry, &name, trials).await
            };
            match baseline {
                Ok(BaselineTrials {
                    outcome: baseline,
                    counts,
                    contaminated_at,
                }) => {
                    report.without_trials = counts;
                    report.without_graded = baseline.graded;
                    report.without_passed = baseline.passed;
                    report.without_pass_rate = baseline.pass_rate;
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
                    } else {
                        if let (Some(with), Some(without)) = (report.pass_rate, baseline.pass_rate)
                        {
                            report.lift = Some(with - without);
                            report.lift_state = LiftState::Measured;
                        } else {
                            report.lift_reason = Some(if baseline.graded == 0 {
                                "without-skill baseline graded zero assertions".to_owned()
                            } else {
                                "without-skill baseline pass rate unavailable".to_owned()
                            });
                        }
                        let without_by_dim: std::collections::HashMap<_, _> = baseline
                            .dims
                            .into_iter()
                            .map(|d| (d.dim, d.passed))
                            .collect();
                        // A dimension missing from the baseline graded nothing
                        // there, so its baseline stays unmeasured (None).
                        for dim in &mut report.dims {
                            dim.without_passed = without_by_dim.get(&dim.dim).copied();
                        }
                    }
                }
                Err(err) => {
                    eprintln!("warning: without-skill baseline for '{name}' failed: {err:#}");
                    report.lift_state = LiftState::Invalid;
                    report.lift_reason = Some(format!("without-skill baseline failed: {err:#}"));
                }
            }
        }
        finish_line(&mut report, mode);

        if format == Format::Json {
            reports_json.push(report_json(&name, &report, mode));
        } else {
            println!("{}", report.line);
            print_case_failures(&name, &report);
        }

        if !report.fixture_warnings.is_empty() {
            for warning in &report.fixture_warnings {
                if strict_fixtures {
                    super::diag!(format, "{name}: FIXTURE-MISS: {warning}");
                } else {
                    super::diag!(format, "{name}: fixture-WARN: {warning}");
                }
            }
            if strict_fixtures && !invalid.contains(&name) {
                invalid.push(name.clone());
            }
        }

        if let Some(pass_rate) = report.pass_rate {
            let dim_rates: Vec<do_harness_db::NewSkillEvalDimRate<'_>> = report
                .dims
                .iter()
                .map(|d| do_harness_db::NewSkillEvalDimRate {
                    dim: d.dim.as_str(),
                    graded: i64::from(d.graded),
                    passed: i64::from(d.passed),
                    without_passed: d.without_passed.map(i64::from),
                })
                .collect();
            do_harness_db::record_eval_run(
                &conn,
                &do_harness_db::NewSkillEval {
                    skill_name: &name,
                    prompt: report.prompt.as_deref(),
                    expected_outcome: report.expected_outcome.as_deref(),
                    pass_rate: Some(pass_rate),
                },
                &do_harness_db::NewSkillEvalRun {
                    skill_name: &name,
                    mode,
                    graded: i64::from(report.graded),
                    passed: i64::from(report.passed),
                    pass_rate: Some(pass_rate),
                    without_pass_rate: report.without_pass_rate,
                    skill_words: Some(report.skill_words),
                    walk_secs: Some(report.walk_secs),
                },
                &dim_rates,
            )
            .await?;
        }

        if bless {
            let approver = approver.as_deref().unwrap_or("unknown");
            bless_skill(&conn, &name, &report, &hashes, approver, format).await?;
        } else if let Some(floor) = do_harness_db::get_skill_bar(&conn, &name, mode).await? {
            match report.pass_rate {
                Some(rate) if rate < floor => {
                    super::diag!(
                        format,
                        "{name}: BAR-MISS: pass_rate {rate:.2} below blessed floor {floor:.2}"
                    );
                    invalid.push(name.clone());
                }
                None if !report.gate_failed && !report.evals_invalid => {
                    super::diag!(
                        format,
                        "{name}: BAR-MISS: no graded assertions to compare with blessed floor {floor:.2}"
                    );
                    if !invalid.contains(&name) {
                        invalid.push(name.clone());
                    }
                }
                _ => {}
            }
        }
        if !bless && !report.gate_failed && !report.evals_invalid {
            if let Some(floor) = do_harness_db::get_lift_floor(&conn, &name, mode).await? {
                if let Some(miss) = lift_floor_miss(&report, floor) {
                    super::diag!(format, "{name}: LIFT-MISS: {miss}");
                    if !invalid.contains(&name) {
                        invalid.push(name.clone());
                    }
                }
            }
        }

        // A fixture that never parsed graded nothing because the input was
        // broken, so it fails the run the same way a failed gate does.
        if (report.gate_failed || report.evals_invalid) && !invalid.contains(&name) {
            invalid.push(name.clone());
        }

        if !invalid.is_empty() && fail_fast {
            break;
        }
    }

    if format == Format::Json {
        println!("{}", serde_json::to_string(&reports_json)?);
    }

    if invalid.is_empty() {
        Ok(())
    } else {
        bail!("eval failed for skill(s): {}", invalid.join(", "))
    }
}

/// Prints one line per failing assertion in text mode, so a sub-1.00 skill is
/// diagnosable without re-grading by hand; `--format json` carries the same
/// detail under `cases`.
fn print_case_failures(name: &str, report: &super::grading::SkillReport) {
    for case in &report.cases {
        for assertion in &case.assertions {
            if !assertion.passed {
                println!(
                    "{name}: CASE-FAIL: case {} ({}, {}): {} -> {}",
                    case.id,
                    case.kind.as_str(),
                    case.dim.as_str(),
                    assertion.spec,
                    assertion.reason
                );
            }
        }
    }
}

/// Appends lift, cost proxies, and the eval mode to the human-readable
/// report line once the baseline has been measured.
fn finish_line(report: &mut super::grading::SkillReport, mode: EvalMode) {
    if report.gate_failed || report.pass_rate.is_none() {
        return;
    }
    let lift = if report.lift_contaminated {
        // Distinct from `n/a`: the baseline ran but is unusable, which is a
        // defect in the fixture/executor rather than a missing measurement.
        "contaminated".to_owned()
    } else {
        report
            .lift
            .map_or_else(|| "n/a".to_owned(), |lift| format!("{lift:+.2}"))
    };
    let fixture = if report.fixture_warnings.is_empty() {
        "ok"
    } else {
        "warn"
    };
    // Reported as completed/requested so a shortfall is visible in the same
    // line a maintainer already reads: one observation can never print as N.
    let trials = report.trials;
    let trials_suffix = if trials.requested > 1 || !trials.complete() {
        format!(" trials={}/{}", trials.completed, trials.requested)
    } else {
        String::new()
    };
    report.line = format!(
        "{} lift={lift} words={} walk={:.1}s mode={mode}{trials_suffix} fixture={fixture}",
        report.line, report.skill_words, report.walk_secs
    );
}

/// Machine-readable eval report including mode, lift, dimensions, and cost.
pub(super) fn report_json(
    name: &str,
    report: &super::grading::SkillReport,
    mode: EvalMode,
) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "mode": mode.as_str(),
        "line": report.line,
        "pass_rate": report.pass_rate,
        "trials": report.trials.completed,
        "trials_requested": report.trials.requested,
        "trials_attempted": report.trials.attempted,
        "without_trials": report.without_trials.completed,
        "without_trials_requested": report.without_trials.requested,
        "without_trials_attempted": report.without_trials.attempted,
        "graded": report.graded,
        "passed": report.passed,
        "gate_failed": report.gate_failed,
        "evals_invalid": report.evals_invalid,
        "lift": report.lift,
        "lift_contaminated": report.lift_contaminated,
        "lift_state": report.lift_state.as_str(),
        "lift_reason": report.lift_reason,
        "without_pass_rate": report.without_pass_rate,
        "without_graded": report.without_graded,
        "without_passed": report.without_passed,
        "skill_words": report.skill_words,
        "walk_secs": report.walk_secs,
        "fixture_warnings": report.fixture_warnings,
        "dims": report.dims.iter().map(|d| serde_json::json!({
            "dim": d.dim.as_str(),
            "graded": d.graded,
            "passed": d.passed,
            "without_passed": d.without_passed,
        })).collect::<Vec<_>>(),
        "cases": &report.cases,
    })
}

/// Returns skill directories that contain a `SKILL.md`, sorted by path.
pub(super) fn discover_skills(skills_root: &Path) -> Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    let entries = fs::read_dir(skills_root).map_err(|error| {
        anyhow::Error::from(crate::exit::UsageError::msg(format!(
            "cannot read skill directory '{}': {error}",
            skills_root.display()
        )))
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            anyhow::Error::from(crate::exit::UsageError::msg(format!(
                "cannot read an entry of '{}': {error}",
                skills_root.display()
            )))
        })?;
        let dir = entry.path();
        if dir.is_dir() && dir.join("SKILL.md").is_file() {
            dirs.push(dir);
        }
    }
    dirs.sort();
    Ok(dirs)
}
