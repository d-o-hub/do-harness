//! `route` split out of `crates/do-harness/src/dispatch.rs` to keep that file under the 500-line ceiling.
#[allow(unused_imports, clippy::wildcard_imports)]
use super::*;

/// Routes a root-bound subcommand.
#[allow(clippy::too_many_lines)]
pub(crate) async fn route(
    root: &Path,
    config_path: Option<PathBuf>,
    cli: Cli,
) -> Result<(), CliError> {
    match cli.command {
        Command::Version { .. }
        | Command::Compliance { .. }
        | Command::Completions { .. }
        | Command::Man { .. } => unreachable!("version/compliance/completions/man handled above"),
        Command::Pr { action } => {
            pr::command::run(root, action, cli.dry_run, cli.config.as_deref())
        }
        Command::DesignReview { action } => {
            design_review::run(root, action).map_err(CliError::Usage)
        }
        Command::Sync {
            switch,
            read_only,
            reset_diverged,
            status,
            format,
        } => {
            crate::sync::run(
                root,
                config_path.as_deref(),
                crate::sync::SyncOpts {
                    switch,
                    read_only,
                    reset_diverged,
                    status,
                },
                cli.dry_run,
                format,
            )
            .await
        }
        Command::Job { action } => match action {
            crate::cli::JobAction::Run {
                spec,
                resume,
                format,
            } => crate::job::run(root, &spec, resume, cli.dry_run, format)
                .await
                .map_err(exit::classify),
            crate::cli::JobAction::Status { id, format } => {
                crate::job::status(root, id.as_deref(), format).map_err(exit::classify)
            }
        },
        crate::cli::Command::Release { action } => {
            let release = match &action {
                crate::cli::ReleaseAction::Prepare { .. } => Some(
                    config::load(root, config_path.as_deref())
                        .await
                        .map_err(CliError::Usage)?
                        .release,
                ),
                _ => None,
            };
            crate::release::run(root, action, release.as_ref(), cli.dry_run).map_err(exit::classify)
        }
        Command::Docs { action } => crate::docs_dispatch::run(root, &action),
        Command::Invariants { action } => invariants::dispatch(root, &action),
        Command::Maintenance {
            prune_beats,
            keep_per_task,
        } => commands::maintenance(root, prune_beats, keep_per_task, cli.dry_run)
            .await
            .map_err(CliError::Usage),
        Command::Cleanup(args) => {
            { crate::cleanup::dispatch(root, cli.dry_run, &args) }.map_err(exit::classify)
        }
        Command::Init {
            language,
            force,
            format,
            no_seed,
            minimal,
            no_gitignore,
            inspect,
        } => {
            if inspect {
                init::run_inspect(root, language, format).map_err(CliError::Usage)?;
                return Ok(());
            }
            let opts = init::InitOpts {
                language,
                force,
                no_seed,
                minimal,
                no_gitignore,
                dry_run: cli.dry_run,
            };
            let mut report = init::init_workspace(root, &opts)
                .await
                .map_err(CliError::Usage)?;
            if !cli.dry_run {
                init::run_baseline(root, &mut report)
                    .await
                    .map_err(CliError::Usage)?;
            }
            init::print_report(&report, root, format);
            if report
                .baseline
                .as_ref()
                .is_some_and(|baseline| baseline.state == init::BaselineState::Red)
            {
                Err(CliError::Verify(anyhow::anyhow!(
                    "initial verification is RED; fix the failures above and re-run init or verify"
                )))
            } else {
                Ok(())
            }
        }
        Command::Setup { action } => match action {
            crate::cli::SetupAction::Web { yes } => {
                crate::setup::web::run(root, yes, cli.dry_run).map_err(CliError::Usage)
            }
        },
        Command::Verify(args) => {
            crate::verify_dispatch::run(
                root,
                config_path,
                args,
                cli.dry_run,
                cli.quiet,
                cli.output,
                cli.config.is_some(),
            )
            .await
        }
        Command::List(args) => {
            let (sets, format) = (args.sets, args.format);
            let cfg = config::load(root, config_path.as_deref())
                .await
                .map_err(CliError::Usage)?;
            if sets {
                report::print_names(&crate::signals::available(&cfg), format)
                    .map_err(CliError::Usage)?;
            } else {
                report::print_names(&cfg.sensor_names(), format).map_err(CliError::Usage)?;
            }
            Ok(())
        }
        Command::Revalidate {
            set,
            input,
            changed,
            since,
            format,
        } => {
            revalidate::run(
                root,
                config_path.as_deref(),
                set,
                changed,
                since,
                input,
                format,
            )
            .await
        }
        Command::Explain {
            set,
            changed,
            since,
            format,
        } => explain::run(root, config_path.as_deref(), set, changed, since, format).await,
        Command::Status {
            set,
            evidence,
            since,
            format,
        } => status::run(root, config_path.as_deref(), set, evidence, format, since).await,
        Command::Loc(args) => {
            let scope = loc::ScopeArgs {
                roots: &args.dir,
                exts: &args.ext,
                test_globs: &args.test_globs,
                paths: &args.paths,
            };
            let outcome = loc::run(root, config_path.as_deref(), args.format, args.warn, &scope)
                .map_err(CliError::Usage)?;
            match loc::gate_failure(outcome, args.strict) {
                Some(message) => Err(CliError::Verify(anyhow::anyhow!(message))),
                None => Ok(()),
            }
        }
        Command::Split(args) => split::run(root, &args.file, args.dry_run, args.target.as_deref())
            .map_err(CliError::Usage),
        Command::Helpers { action } => crate::helpers::run(root, action).map_err(|err| match err {
            crate::helpers::HelperError::Violation(message) => {
                CliError::Verify(anyhow::anyhow!(message))
            }
            crate::helpers::HelperError::Usage(message) => {
                CliError::Usage(anyhow::anyhow!(message))
            }
        }),
        Command::InitDb {
            check,
            dry_run,
            yes,
        } => commands::init_db(
            root,
            &commands::InitDbOpts {
                check,
                dry_run,
                yes,
            },
        )
        .await
        .map_err(CliError::Usage),
        Command::Seed { prune } => commands::seed(root, prune, cli.dry_run)
            .await
            .map_err(CliError::Usage),
        Command::Task { action } => commands::task_cmd(root, action, cli.dry_run)
            .await
            .map_err(CliError::Usage),
        Command::Trace { action } => commands::trace_cmd(root, action)
            .await
            .map_err(CliError::Usage),
        Command::Distill(args) => {
            if args.from_strikes {
                distill_strikes::scaffold_from_strikes(
                    root,
                    args.skill.as_deref(),
                    args.task,
                    args.min_strikes.unwrap_or(telemetry::FAIL_FAST_STRIKES),
                    args.dry_run,
                    args.format,
                )
                .await
                .map_err(CliError::Usage)?;
                return Ok(());
            }
            let Some(skill) = args.skill else {
                return Err(CliError::Usage(anyhow::anyhow!(
                    "distill requires --skill (or --from-strikes to scaffold from recorded strikes)"
                )));
            };
            let Some(pattern) = args.pattern else {
                return Err(CliError::Usage(anyhow::anyhow!(
                    "distill requires --pattern describing the generalized fix"
                )));
            };
            let Some(from_trace) = args.from_trace else {
                return Err(CliError::Usage(anyhow::anyhow!(
                    "distill requires evidence: pass --from-trace <id> of a resolved trace (see do-harness trace add)"
                )));
            };
            distill::distill(
                root,
                &skill,
                &pattern,
                args.description.as_deref(),
                Some(from_trace),
                args.to_fixture,
                args.dry_run,
                args.format,
            )
            .await
            .map_err(CliError::Usage)
        }
        Command::Errors { action } => commands::errors_cmd(root, action)
            .await
            .map_err(CliError::Usage),
        Command::Eval(args) => eval::run_eval(
            root,
            eval::EvalOpts {
                skill: args.skill.as_deref(),
                bless: args.bless,
                list_skills: args.list_skills,
                fail_fast: args.fail_fast,
                dry_run: args.dry_run,
                format: args.format,
                approver: args.approver.as_deref(),
                no_lift: args.no_lift,
                agent_cmd: args.agent_cmd.as_deref(),
                agent_env: &args.agent_env,
                agent_executor: args.agent_executor.as_deref(),
                agent_network: args.agent_network.as_deref(),
                agent_timeout_secs: args.agent_timeout,
                strict_fixtures: args.strict_fixtures,
                trials: args.trials,
                drift: args.drift,
                history: args.history.then_some(eval::HistoryRequest {
                    compare: args.compare,
                    limit: args.limit,
                }),
                compare: args.compare_revisions.then(|| eval::CompareRequest {
                    base: args.compare_base.as_deref().unwrap_or("HEAD"),
                    head: args.compare_head.as_deref().unwrap_or("HEAD"),
                }),
                root_selection: if args.root_skill_only {
                    eval::RootSelection::RootOnly
                } else if args.root_skill {
                    eval::RootSelection::IncludeRoot
                } else {
                    eval::RootSelection::NestedOnly
                },
                agent_model: args.agent_model.as_deref(),
                plan: args.plan.then(|| eval::PlanRequest {
                    base: args.base.as_deref().unwrap_or("HEAD"),
                    head: args.head.as_deref().unwrap_or("HEAD"),
                    config: config_path.as_deref(),
                }),
            },
        )
        .await
        .map_err(exit::classify),
        Command::Hook { action } => {
            commands::hook(root, config_path.as_deref(), action, cli.dry_run)
                .await
                .map_err(CliError::Usage)
        }
        Command::Doctor {
            action,
            format,
            strict,
            client_profile,
            client_probe,
        } => match action {
            Some(DoctorAction::PrPolicy { format: sub_format }) => {
                pr::policy::run(root, sub_format.unwrap_or(format))
            }
            None => doctor::run(
                root,
                format,
                strict,
                client_profile.as_deref(),
                client_probe,
            )
            .await
            .map_err(exit::classify),
        },
        Command::AuditChain { format } => commands::audit_chain_cmd(root, format)
            .await
            .map_err(CliError::Verify),
        Command::Dora {
            days,
            format,
            record,
            source,
            now,
        } => dora::command::run(root, days, format, record, source, now).await,
        Command::CiExplain { run_id, format } => ci_explain::run(root, &run_id, format).await,
        Command::Learn { args } => {
            if !args.draft {
                return Err(CliError::Usage(anyhow::anyhow!(
                    "learn requires --draft: it only proposes changes, never applies them"
                )));
            }
            let () = learn::run(root, Some(args.days), Some(args.min_fires), args.format)
                .await
                .map_err(CliError::Usage)?;
            Ok(())
        }
        Command::Metrics {
            action,
            format,
            sensor,
            skill,
            since,
            scope,
            task,
            branch,
            all,
        } => {
            let filter = metrics::MetricsFilter {
                sensor: sensor.as_deref(),
                skill: skill.as_deref(),
                since: since.as_deref(),
                until: None,
                scope: scope.as_deref(),
                task,
                branch: branch.as_deref(),
                all,
            };
            metrics::dispatch(root, action, format, filter).await
        }
        Command::Migrate(args) => {
            crate::migrate::run(
                root,
                config_path.as_deref(),
                args.diff,
                args.write,
                args.format,
            )
            .await
        }
        Command::Report(args) => {
            let filter = metrics::MetricsFilter {
                sensor: args.sensor.as_deref(),
                skill: None,
                since: args.since.as_deref(),
                until: args.until.as_deref(),
                scope: args.scope.as_deref(),
                task: args.task,
                branch: args.branch.as_deref(),
                all: args.all,
            };
            crate::reports::run(root, &filter, args.format).await
        }
        Command::Timeline(args) if args.capture => {
            crate::timeline::capture_run(
                root,
                args.client.as_deref().unwrap_or_default(),
                args.session.as_deref().unwrap_or_default(),
                args.signal_set.as_deref().unwrap_or_default(),
                args.task,
            )
            .await
        }
        Command::Timeline(args) => crate::timeline::run(
            root,
            &args.evidence,
            &args.status,
            args.format,
            args.out.as_deref(),
        )
        .map_err(CliError::Usage),
        Command::Sensor(args) => match args.action {
            crate::cli::SensorAction::New(args) => {
                crate::sensor_new::run(root, config_path.as_deref(), &args, cli.dry_run).await
            }
        },
        Command::Lint(args) => crate::lint::run(root, args.format, &args.options()).await,
        Command::Overlap { threshold, format } => {
            overlap::run_overlap(root, threshold, format).map_err(CliError::Usage)
        }
        Command::Skills { action } => skills::run(root, action),
        Command::Feedback { action } => feedback::run(root, action, cli.dry_run)
            .await
            .map_err(exit::classify),
    }
}
