//! Orchestrates a full `do-harness eval` run.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use do_harness_types::EvalMode;

use crate::report::Format;

use super::EvalOpts;
use super::agent::{AgentSpec, Fixture, check_skill_agent};
use super::bless::bless_skill;
use super::fixture::{AgentMode, fixture_diagnostics, input_policy};
use super::grading::{
    FixtureInputs, GateOutcome, LiftState, gate_and_parse, invalid_fixture, lift_floor_miss,
    load_evals, report_from_outcome, skill_words, vacuous_miss,
};
use super::render::{finish_line, print_case_failures, report_json};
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
        agent_env,
        agent_executor,
        agent_network,
        agent_timeout_secs,
        strict_fixtures,
        trials,
        drift,
    } = opts;
    if trials == 0 {
        bail!(crate::exit::UsageError::msg("--trials must be at least 1"));
    }
    // The allowed credential names are validated before any sandbox or state
    // is created, so a malformed flag never reaches a trial (#805).
    if agent_cmd.is_some() {
        super::agent_state::validate_allowed_env(agent_env)
            .map_err(crate::exit::UsageError::wrap)?;
    }
    if agent_executor.is_some() && agent_cmd.is_none() {
        bail!(crate::exit::UsageError::msg(
            "--agent-executor describes how an agent trial runs; pass --agent-cmd with it"
        ));
    }
    let isolation = super::agent_isolation::Request {
        executor: agent_executor.map(str::to_owned),
        network: match agent_network {
            Some(value) => super::agent_isolation::Network::parse(value)
                .map_err(crate::exit::UsageError::wrap)?,
            None => super::agent_isolation::Network::Blocked,
        },
    };
    // The declared executor is verified before any skill, trial, sandbox or
    // state write: an isolated request that cannot be proven denies itself
    // instead of running uncontained (#805).
    let probe = {
        let request = isolation.clone();
        let allowed = agent_env.to_vec();
        tokio::task::spawn_blocking(move || super::agent_isolation::verify(&request, &allowed))
            .await
            .context("isolation verification task failed")
            .map_err(crate::exit::UsageError::wrap)?
            .map_err(crate::exit::UsageError::wrap)?
    };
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
    // Drift is read-only diagnostics: it reads fixtures and the blessed
    // baselines but never runs a trial, blesses, or writes anything (#885).
    if drift {
        return super::drift::run_drift(root, &entries, &conn, format).await;
    }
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
        allowed_env: agent_env.to_vec(),
        executor: isolation.executor.clone(),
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
                GateOutcome::Ready { structure, evals } => match input_policy(root, &evals) {
                    Ok(inputs) => {
                        let fixture = Fixture {
                            real_root: root,
                            skill_dir: &entry,
                            name: &name,
                            evals: &evals,
                            inputs: &inputs,
                        };
                        let BaselineTrials {
                            outcome, counts, ..
                        } = check_skill_agent(&fixture, spec, false, trials).await?;
                        let mut report = report_from_outcome(
                            &name,
                            &structure,
                            outcome,
                            skill_words(&entry),
                            fixture_diagnostics(&evals, AgentMode::Agent),
                        );
                        report.trials = counts;
                        report.fixture_inputs =
                            Some(FixtureInputs::new(evals.fixture_version, &inputs));
                        report
                    }
                    Err(err) => invalid_fixture(&name, &structure, &format!("{err:#}")),
                },
                GateOutcome::Failed(report)
                | GateOutcome::NoEvals(report)
                | GateOutcome::InvalidEvals(report) => report,
            }
        } else {
            let (report, _counts) =
                check_skill_trials(root, &entry, &name, &gate_script, trials).await?;
            report
        };

        // One policy per run, recorded with every report: both arms share
        // the fixture and the executor, so an equal digest proves they ran
        // under the same declared conditions (#805).
        report.isolation = match &probe {
            Some(evidence) => super::agent_isolation::Policy::isolated(
                &isolation,
                evidence.clone(),
                agent_env,
                report.fixture_inputs.as_ref(),
            ),
            None => super::agent_isolation::Policy::trusted_local(agent_env),
        };
        report.mode = mode;
        report.lift_state = if no_lift {
            LiftState::Disabled
        } else if report.gate_failed || report.fixture.evals_invalid() || report.pass_rate.is_none()
        {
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
                        // The same fixture, so the same declaration: the
                        // baseline is the identical task without the guidance,
                        // never a task with a different readable input set.
                        let inputs = input_policy(root, &evals)?;
                        let fixture = Fixture {
                            real_root: root,
                            skill_dir: &entry,
                            name: &name,
                            evals: &evals,
                            inputs: &inputs,
                        };
                        check_skill_agent(&fixture, spec, true, trials).await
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
                None if !report.gate_failed && !report.fixture.evals_invalid() => {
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
        if !bless && !report.gate_failed && !report.fixture.evals_invalid() {
            if let Some(floor) = do_harness_db::get_lift_floor(&conn, &name, mode).await? {
                if let Some(miss) = lift_floor_miss(&report, floor) {
                    super::diag!(format, "{name}: LIFT-MISS: {miss}");
                    if !invalid.contains(&name) {
                        invalid.push(name.clone());
                    }
                }
            }
        }

        // A fixture that graded nothing, or graded assertions and passed none
        // of them, measured nothing: it fails the run without needing a blessed
        // floor, the same way a suite that discovered no skill does.
        if !bless && !report.gate_failed && !report.fixture.evals_invalid() {
            if let Some(miss) = vacuous_miss(&report) {
                super::diag!(format, "{name}: VACUOUS-MISS: {miss}");
                if !invalid.contains(&name) {
                    invalid.push(name.clone());
                }
            }
        }

        // A fixture that never parsed graded nothing because the input was
        // broken, so it fails the run the same way a failed gate does.
        if (report.gate_failed || report.fixture.evals_invalid()) && !invalid.contains(&name) {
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
