//! `doctor` subcommand: binary resolution, git hook health, and state-database
//! migration skew.

use std::path::Path;

use anyhow::Result;

use crate::dbcheck;
use crate::hook_script::BinSource;
use crate::hooks;
#[cfg(test)]
use crate::hooks::HookOwner;
use crate::report::Format;

mod checks;
mod client_profile;
mod pin;

use checks::{
    AdoptionChecks, check_sensor_argv, check_task_export, config_schema, helper_portability,
    hook_line,
};
mod portability;
use portability::{shell_routed_baseline, shell_routed_count};

/// Outcome of the event-chain tamper audit, computed once so both output
/// formats report it. Before this existed the audit ran only in the text
/// branch, so `--format json` reported `ok: true` on a tampered chain.
enum ChainStatus {
    /// No state database is present, so there is nothing to audit.
    Absent,
    /// The state database is newer than this binary, so the audit cannot run.
    Skipped,
    /// The chain verified end to end.
    Intact { count: i64 },
    /// The first divergence was found at `seq`.
    Tampered { seq: i64 },
    /// The chain could not be read.
    Unreadable,
}

impl ChainStatus {
    fn to_json(&self) -> serde_json::Value {
        match self {
            Self::Absent => serde_json::Value::Null,
            Self::Skipped => serde_json::json!({ "status": "skipped" }),
            Self::Intact { count } => serde_json::json!({ "status": "intact", "count": count }),
            Self::Tampered { seq } => serde_json::json!({ "status": "tampered", "seq": seq }),
            Self::Unreadable => serde_json::json!({ "status": "unreadable" }),
        }
    }
}

/// Runs diagnostic checks covering binary resolution, git hook status, and
/// state-database migration skew.
///
/// A missing git repository is a discovery problem (exit 2): the doctor cannot
/// run at all, which is the same class as `hook status` reporting it. A check
/// that runs and fails — including an unreadable state database, which is
/// itself a doctor finding — stays a verification failure (exit 1).
pub async fn run(
    root: &Path,
    format: Format,
    strict: bool,
    profile: Option<&Path>,
    client_probe: bool,
) -> Result<()> {
    let git_dir = hooks::find_git_dir(root).map_err(crate::exit::UsageError::wrap)?;
    let status = hooks::status(&git_dir, root);
    run_with_status(root, format, strict, &status, profile, client_probe).await
}

/// Reads the task-health counters used by the doctor's event-log checks.
///
/// # Errors
///
/// Returns an error when the state database cannot be connected or queried;
/// the caller records that as a failure instead of the all-clear.
async fn read_task_health(root: &Path) -> Result<(i64, Option<i64>)> {
    let conn = do_harness_db::connect_and_migrate(root).await?;
    let orphans = do_harness_db::count_tasks_without_added_event(&conn).await?;
    let latest = do_harness_db::latest_task_update(&conn).await?;
    Ok((orphans, latest))
}

/// Core diagnostics over an already-resolved hook/binary status.
///
/// Split from [`run`] so tests are hermetic: binary resolution reads
/// `DO_HARNESS_BIN`/`PATH`, and a test that expects a missing binary must not
/// inherit the caller's resolved binary.
#[allow(clippy::too_many_lines)]
pub(crate) async fn run_with_status(
    root: &Path,
    format: Format,
    strict: bool,
    status: &hooks::HookStatus,
    profile: Option<&Path>,
    client_probe: bool,
) -> Result<()> {
    let mut failures: Vec<String> = Vec::new();

    let bin_path = status.binary.path();
    let bin_source_desc = describe_binary(&status.binary);
    let bin_ok = status.binary.present();

    if !bin_ok {
        failures.push(format!("binary missing at {}", bin_path.display()));
    }

    if strict && status.binary.is_in_target_dir() {
        failures.push(format!(
            "binary is under target/ in strict mode: {}",
            bin_path.display()
        ));
    }

    if status.is_shadowed() {
        let cfg = status.core_hooks_path.as_deref().unwrap_or("configured");
        failures.push(format!(
            "one or more managed git hooks shadowed by core.hooksPath={cfg}"
        ));
    }

    // A managed hook that drifted from the template still runs *a* gate, so
    // nothing else notices the live policy is the old one; the content
    // comparison makes the drift a failure instead of a silent skew.
    let hook_drift = checks::check_hook_drift(root, status).await;
    failures.extend(hook_drift.iter().cloned());

    let hooks_satisfied = status.is_all_satisfied();
    // Shadowing already has its own failure above; a second message claiming
    // the hooks are neither managed nor delegated would misstate the cause.
    if strict && !status.ownership.is_satisfied() {
        failures.push(
            "one or more git hooks are neither managed by do-harness nor delegated in strict mode"
                .to_owned(),
        );
    }

    // Helper portability is advisory (no failure): the shipped helpers all
    // have native implementations, and the report shows whether the effective
    // config still routes one through its POSIX-shell wrapper.
    let helper_status = helper_portability(root).await;

    // A sensor whose argv names a missing file can still exit 0, so the gate
    // goes green over an unmeasured tree.
    let (sensor_argv_missing, config_error) = check_sensor_argv(root).await;
    if let Some(err) = config_error {
        failures.push(format!("sensor config unreadable: {err}"));
    }
    // Configuration schema skew is actionable: a newer key set cannot be
    // interpreted by this binary, and an older file should be migrated rather
    // than hand-edited across releases.
    if let Some(version) = config_schema(root) {
        if version > crate::config::CONFIG_SCHEMA_VERSION {
            failures.push(format!(
                "do-harness.toml declares schema version {version}, newer than this binary ({}); upgrade do-harness",
                crate::config::CONFIG_SCHEMA_VERSION
            ));
        } else if version < crate::config::CONFIG_SCHEMA_VERSION {
            failures.push(format!(
                "do-harness.toml schema version {version} is outdated; run: do-harness migrate --write"
            ));
        }
    }
    if strict {
        for missing in &sensor_argv_missing {
            failures.push(format!(
                "sensor '{}' argv path missing: {}",
                missing.sensor, missing.arg
            ));
        }
    }

    // Adoption checks (#919): a vacuous sensor pack or a lost skill file
    // fails closed in both modes, never as a green, measured tree.
    let adoption = AdoptionChecks::run(root, &mut failures).await;

    // The tracked pin can drift a release behind while every local check stays
    // green, so it is compared here; the verdict is advisory and never a
    // failure, and a host that cannot reach the upstream tag list says so.
    let pin_verdict = pin::check(root, &pin::upstream_repo()).await;

    let db_res = dbcheck::probe(root).await;
    let db_ok = match &db_res {
        Ok(health) => !health.is_blocking(),
        Err(_) => false,
    };
    // A database newer than this binary cannot be opened for the task and
    // chain checks either; running them would report the same skew three
    // times as "unreadable" and bury the one actionable failure.
    let db_blocked = matches!(&db_res, Ok(health) if health.is_blocking());
    if let Err(e) = &db_res {
        failures.push(format!("state database unreadable: {e:#}"));
    } else if let Ok(health) = &db_res {
        if health.is_blocking() {
            let (_, line) = health.render();
            failures.push(line);
        }
    }

    // Out-of-band task writes leave tasks with no TaskAdded event; they break
    // the append-only workflow log and would otherwise go unnoticed. A read
    // failure must not masquerade as the all-clear: it is recorded as a
    // failure and the counts serialize as null instead of zero.
    let task_health = if db_blocked {
        None
    } else if do_harness_db::db_path(root).exists() {
        match read_task_health(root).await {
            Ok(pair) => Some(pair),
            Err(err) => {
                failures.push(format!("task/event checks unreadable: {err:#}"));
                None
            }
        }
    } else {
        Some((0, None))
    };
    let (orphan_tasks, stale_export) = match task_health {
        Some((orphans, latest_task_update)) => {
            if orphans > 0 {
                failures.push(format!(
                    "{orphans} task(s) have no TaskAdded event (out-of-band write)"
                ));
            }
            let stale = check_task_export(root, latest_task_update, &mut failures).await;
            (Some(orphans), Some(stale))
        }
        None => (None, None),
    };

    // The event-chain audit is tamper evidence and must run in BOTH output
    // modes: it used to live only in the text branch, so `--format json`
    // assembled and returned its report before the audit ran, reporting
    // `ok: true` on a tampered chain.
    let chain = if db_blocked {
        ChainStatus::Skipped
    } else if do_harness_db::db_path(root).exists() {
        match crate::audit::audit_chain(root).await {
            Ok(crate::audit::ChainReport::Intact { count }) => ChainStatus::Intact { count },
            Ok(crate::audit::ChainReport::Tampered { seq }) => {
                failures.push(format!("event chain tampered at seq {seq}"));
                ChainStatus::Tampered { seq }
            }
            Err(err) => {
                failures.push(format!("event chain unreadable: {err:#}"));
                ChainStatus::Unreadable
            }
        }
    } else {
        ChainStatus::Absent
    };

    // Client capability claims are opt-in: without a profile the report is
    // unchanged, and a required claim only fails the run under `--strict`.
    let client_report = client_profile::evaluate_optional(profile, client_probe).await?;
    if strict {
        if let Some(report) = &client_report {
            failures.extend(report.required_failures());
        }
    }

    if format == Format::Json {
        let json = serde_json::json!({
            "ok": failures.is_empty(),
            "binary": {
                "present": bin_ok,
                "source": bin_source_desc,
                "path": bin_path.display().to_string(),
                "in_target_dir": status.binary.is_in_target_dir()
            },
            "hooks": {
                "pre_commit": status.pre_commit,
                "pre_push": status.pre_push,
                "commit_msg": status.commit_msg,
                "pre_merge_commit": status.pre_merge_commit,
                "pre_commit_shadowed": status.pre_commit_shadowed,
                "pre_push_shadowed": status.pre_push_shadowed,
                "commit_msg_shadowed": status.commit_msg_shadowed,
                "pre_merge_commit_shadowed": status.pre_merge_commit_shadowed,
                "shadowed": status.is_shadowed(),
                "stale": hook_drift,
                "satisfied": hooks_satisfied,
                "ownership": {
                    "pre_commit": status.ownership.pre_commit.as_str(),
                    "pre_push": status.ownership.pre_push.as_str(),
                    "commit_msg": status.ownership.commit_msg.as_str(),
                    "pre_merge_commit": status.ownership.pre_merge_commit.as_str()
                }
            },
            "helpers": helper_status
                .iter()
                .map(|helper| serde_json::json!({
                    "name": helper.name,
                    "native": helper.native,
                    "shell": helper.shell,
                    "argv": helper.argv
                }))
                .collect::<Vec<_>>(),
            "database_ok": db_ok,
            "event_chain": chain.to_json(),
            "client_capability": client_report
                .as_ref()
                .map_or(serde_json::Value::Null, client_profile::ClientReport::to_json),
            "tracked_pin": pin_verdict.to_json(),
            "adoption": adoption.to_json(),
            "orphan_tasks": orphan_tasks,
            "stale_task_export": stale_export,
            "sensor_argv": {
                "missing": sensor_argv_missing
                    .iter()
                    .map(|missing| serde_json::json!({
                        "sensor": missing.sensor,
                        "path": missing.arg
                    }))
                    .collect::<Vec<_>>()
            },
            "failures": failures
        });
        println!("{json}");
    } else {
        println!("Doctor Summary:");
        println!("===============");

        if bin_ok {
            println!(
                "  [OK] Binary resolution: {bin_source_desc} ({})",
                bin_path.display()
            );
        } else {
            println!(
                "  [FAIL] Binary resolution: {bin_source_desc} ({}) - file missing",
                bin_path.display()
            );
        }

        if status.binary.is_in_target_dir() {
            eprintln!(
                "warning: resolved do-harness binary is under Cargo target/; cargo clean will remove it: {}",
                bin_path.display()
            );
        }

        let pre_commit_config = hooks::ownership::has_pre_commit_config(root);
        let stale = |name: &str| {
            hook_drift
                .iter()
                .any(|failure| failure.contains(&format!("'{name}'")))
        };
        for (name, owner, shadowed) in [
            (
                "pre-commit",
                status.ownership.pre_commit,
                status.pre_commit_shadowed,
            ),
            (
                "pre-push",
                status.ownership.pre_push,
                status.pre_push_shadowed,
            ),
            (
                "commit-msg",
                status.ownership.commit_msg,
                status.commit_msg_shadowed,
            ),
            (
                "pre-merge-commit",
                status.ownership.pre_merge_commit,
                status.pre_merge_commit_shadowed,
            ),
        ] {
            println!(
                "{}",
                hook_line(
                    name,
                    owner,
                    shadowed,
                    stale(name),
                    status.core_hooks_path.as_deref(),
                    pre_commit_config,
                )
            );
        }

        for helper in &helper_status {
            let argv = helper.argv.join(" ");
            if helper.shell {
                let wrapper = helper.argv.last().map_or("(none)", String::as_str);
                println!(
                    "  [WARN] helper portability: {} configured to run POSIX shell {}; use the native command: {}",
                    helper.name,
                    wrapper,
                    helper.native_argv.join(" ")
                );
            } else {
                println!("  [OK] helper portability: {} native ({argv})", helper.name);
            }
        }

        // The shell-routed-sensor ratchet (#684): the count may only shrink.
        // A missing baseline is a warning, not a pass — a ratchet without its
        // number cannot fail.
        let shell_routed = shell_routed_count(root).await;
        match shell_routed_baseline(root) {
            Some(baseline) if shell_routed > baseline => {
                let line = format!(
                    "{shell_routed} shell-routed sensors exceed the portability baseline of {baseline}; port the new sensor natively or record the decision"
                );
                println!("  [FAIL] helper portability: {line}");
                failures.push(line);
            }
            Some(baseline) => println!(
                "  [OK] helper portability: {shell_routed} shell-routed sensors within the baseline of {baseline}"
            ),
            None => {
                println!(
                    "  [WARN] helper portability: {shell_routed} shell-routed sensors; no shell-routed-sensors baseline recorded in plans/baselines.json"
                );
            }
        }

        match &db_res {
            Ok(health) => {
                let (mark, line) = health.render();
                println!("  [{mark}] state database: {line}");
            }
            Err(err) => {
                println!("  [FAIL] state database: unreadable ({err:#})");
            }
        }

        match orphan_tasks {
            Some(0) => println!("  [OK] event log: no orphan tasks"),
            Some(count) => println!(
                "  [FAIL] event log: {count} task(s) without a TaskAdded event (out-of-band write)"
            ),
            None if db_blocked => println!(
                "  [SKIP] event log: not checked (state database is newer than this binary)"
            ),
            None => println!("  [FAIL] event log: unreadable (see failures)"),
        }

        match stale_export {
            Some(true) => println!("  [FAIL] task export: plans/tasks.json lags the database"),
            Some(false) => println!("  [OK] task export: up to date or absent"),
            None if db_blocked => println!(
                "  [SKIP] task export: not checked (state database is newer than this binary)"
            ),
            None => println!("  [FAIL] task export: unreadable (see failures)"),
        }

        match &chain {
            ChainStatus::Absent => {}
            ChainStatus::Skipped => println!(
                "  [SKIP] event chain: not checked (state database is newer than this binary)"
            ),
            ChainStatus::Intact { count } => {
                println!("  [OK] event chain: intact ({count} event(s))");
            }
            ChainStatus::Tampered { seq } => {
                println!("  [FAIL] event chain: tampered at seq {seq}");
            }
            ChainStatus::Unreadable => {
                println!("  [FAIL] event chain: unreadable (see failures)");
            }
        }

        adoption.render_text();

        println!("{}", pin_verdict.line());

        if let Some(report) = &client_report {
            for line in report.render_text() {
                println!("{line}");
            }
        }

        if failures.is_empty() {
            println!("\nDoctor checks passed.");
        }
    }

    if failures.is_empty() {
        Ok(())
    } else {
        anyhow::bail!("doctor check failed: {}", failures.join("; "))
    }
}

pub(crate) fn describe_binary(source: &BinSource) -> String {
    match source {
        BinSource::Env(path) => format!("env:{}", path.display()),
        BinSource::Path(path) => format!("path:{}", path.display()),
        BinSource::Repo(path) => format!("repo:{}", path.display()),
    }
}

#[cfg(test)]
#[path = "doctor_tests.rs"]
mod tests;
