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
    report_from_outcome, skill_words, vacuous_miss,
};
use super::render::{finish_line, print_case_failures, report_json};
use super::resolution::resolve_skills;
use super::trials::{BaselineTrials, check_skill_trials};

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
        plan,
        history,
        compare,
        root_selection,
        agent_model,
    } = opts;
    // Planning is the one eval mode that touches neither the database nor a
    // sandbox: it reads the diff and the `[eval-plan]` table and reports the
    // selection, so it runs before any state is created (#883).
    if let Some(request) = &plan {
        return super::plan::run_plan(root, request, format).await;
    }
    // History is the second read-only mode: it lists recorded runs and pairs
    // the comparable ones, without running a trial or writing a row (#878).
    if let Some(request) = &history {
        return super::history::run_history(root, skill, request, format).await;
    }
    // Revision comparison runs frozen cases against isolated snapshots of both
    // revisions and reports per-case transitions (#884). It never touches the
    // caller's working tree or the state database.
    if let Some(request) = &compare {
        if trials != 1 {
            bail!(crate::exit::UsageError::msg(
                "--compare-revisions requires exactly one deterministic trial per side"
            ));
        }
        return super::compare::run_compare(root, request, root_selection, skill, format).await;
    }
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
    // Resolution happens once, up front: every downstream consumer (listing,
    // hashing, grading, baseline keys) uses the same resolved path and stable
    // logical identity (#895).
    let resolved = resolve_skills(root, root_selection, skill)?;

    if list_skills {
        if format == Format::Json {
            let names: Vec<_> = resolved.iter().map(|s| s.name.as_str()).collect();
            println!("{}", serde_json::to_string(&names)?);
        } else {
            for s in &resolved {
                println!("{} ({})", s.name, s.origin.as_str());
            }
        }
        return Ok(());
    }
    let approver = if bless {
        Some(crate::approver::resolve(approver, root)?)
    } else {
        None
    };

    // A suite that discovered nothing would report success without evaluating a
    // single skill, so it fails before any state is created or baseline written.
    if resolved.is_empty() {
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
        let dirs: Vec<PathBuf> = resolved.iter().map(|s| s.dir.clone()).collect();
        return super::drift::run_drift(root, &dirs, &conn, format).await;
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

    for resolved_skill in &resolved {
        let entry = &resolved_skill.dir;
        let name = &resolved_skill.name;

        let hashes = crate::eval_integrity::grader_hashes(entry)
            .await
            .context(format!("failed to hash graders for skill '{name}'"))?;
        let baseline = do_harness_db::get_grader_baseline(&conn, name).await?;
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
            match gate_and_parse(entry, name, &gate_script).await? {
                GateOutcome::Ready { structure, evals } => match input_policy(root, &evals) {
                    Ok(inputs) => {
                        let fixture = Fixture {
                            real_root: root,
                            skill_dir: entry,
                            name,
                            evals: &evals,
                            inputs: &inputs,
                        };
                        let BaselineTrials {
                            outcome, counts, ..
                        } = check_skill_agent(&fixture, spec, false, trials).await?;
                        let mut report = report_from_outcome(
                            name,
                            &structure,
                            outcome,
                            skill_words(entry),
                            fixture_diagnostics(&evals, AgentMode::Agent),
                        );
                        report.trials = counts;
                        report.fixture_inputs =
                            Some(FixtureInputs::new(evals.fixture_version, &inputs));
                        report
                    }
                    Err(err) => invalid_fixture(name, &structure, &format!("{err:#}")),
                },
                GateOutcome::Failed(report)
                | GateOutcome::NoEvals(report)
                | GateOutcome::InvalidEvals(report) => report,
            }
        } else {
            let (report, _counts) =
                check_skill_trials(root, entry, name, &gate_script, trials).await?;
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
            super::lift::measure(root, entry, name, agent_spec.as_ref(), trials, &mut report)
                .await?;
        }
        report.task = Some(super::task::TaskReport::build(
            &report.cases,
            (!report.without_cases.is_empty()).then_some(report.without_cases.as_slice()),
            trials,
        ));
        finish_line(&mut report, mode);

        if format == Format::Json {
            // Provenance: the report names the layout the graded skill came
            // from, so a repository-root product skill and a tooling skill
            // under `.agents/skills` are never confused in a consumer (#895).
            let mut report_value = report_json(name, &report, mode);
            report_value["origin"] = serde_json::json!(resolved_skill.origin.as_str());
            reports_json.push(report_value);
        } else {
            println!("{}", report.line);
            print_case_failures(name, &report);
        }

        if !report.fixture_warnings.is_empty() {
            for warning in &report.fixture_warnings {
                if strict_fixtures {
                    super::diag!(format, "{name}: FIXTURE-MISS: {warning}");
                } else {
                    super::diag!(format, "{name}: fixture-WARN: {warning}");
                }
            }
            if strict_fixtures && !invalid.contains(name) {
                invalid.push(name.clone());
            }
        }

        if let Some(pass_rate) = report.pass_rate {
            // The identity is recorded with the score it produced: a pass rate
            // whose grader, executor, policy, model or protocol is unknown is a
            // number a later comparison cannot use (#878).
            let identity = super::identity::build(
                entry,
                &hashes,
                &report,
                super::identity::model_label(mode, agent_model),
                if no_lift { "disabled" } else { "measured" },
            )
            .await?;
            let record = identity.record();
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
            do_harness_db::record_eval_run_with_identity(
                &conn,
                &do_harness_db::NewSkillEval {
                    skill_name: name,
                    prompt: report.prompt.as_deref(),
                    expected_outcome: report.expected_outcome.as_deref(),
                    pass_rate: Some(pass_rate),
                },
                &do_harness_db::NewSkillEvalRun {
                    skill_name: name,
                    mode,
                    graded: i64::from(report.graded),
                    passed: i64::from(report.passed),
                    pass_rate: Some(pass_rate),
                    without_pass_rate: report.without_pass_rate,
                    skill_words: Some(report.skill_words),
                    walk_secs: Some(report.walk_secs),
                },
                &record,
                &dim_rates,
            )
            .await?;
        }

        if bless {
            let approver = approver.as_deref().unwrap_or("unknown");
            bless_skill(&conn, name, &report, &hashes, approver, format).await?;
        } else if let Some(floor) = do_harness_db::get_skill_bar(&conn, name, mode).await? {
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
                    if !invalid.contains(name) {
                        invalid.push(name.clone());
                    }
                }
                _ => {}
            }
        }
        if !bless && !report.gate_failed && !report.fixture.evals_invalid() {
            if let Some(floor) = do_harness_db::get_lift_floor(&conn, name, mode).await? {
                if let Some(miss) = lift_floor_miss(&report, floor) {
                    super::diag!(format, "{name}: LIFT-MISS: {miss}");
                    if !invalid.contains(name) {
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
                if !invalid.contains(name) {
                    invalid.push(name.clone());
                }
            }
        }

        // A fixture that never parsed graded nothing because the input was
        // broken, so it fails the run the same way a failed gate does.
        if (report.gate_failed || report.fixture.evals_invalid()) && !invalid.contains(name) {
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
