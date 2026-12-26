//! Connection, schema, and repository management for the do-harness local
//! libSQL store.
//!
//! Module layout:
//! - [`root`] — workspace root discovery
//! - [`mod@migrate`] — connection and embedded migrations
//! - [`repo`] — execution tables (tasks, invariants)
//! - [`repo_exec`] — beats and error signatures
//! - [`repo_scope`] — signature lifecycle (reset, list, clear)
//! - [`repo_sensors`] — sensor findings telemetry and bless history
//! - [`repo_dora`] — append-only DORA deployment snapshots
//! - [`repo_trace`] — execution traces
//! - [`repo_heuristic`] — distilled heuristics
//! - [`repo_skill_eval`] — latest skill evaluations
//! - [`repo_eval`] — eval-run history, skill bars, grader baselines
//! - [`repo_workflow`] — append-only workflow events + transactional commands
//! - [`query`] — generic parameterized read-only helpers

#![forbid(unsafe_code)]

pub mod error;
pub mod migrate;
pub mod migrate_catalog;
pub mod query;
pub mod repo;
pub mod repo_coordination;
pub mod repo_dora;
pub mod repo_eval;
pub mod repo_exec;
pub mod repo_heuristic;
pub mod repo_metrics;
pub mod repo_scope;
pub mod repo_sensors;
pub mod repo_skill_eval;
pub mod repo_trace;
pub mod repo_workflow;
pub mod root;
pub mod tx;

pub use error::{DbError, Result, retry_on_busy};

/// Re-exported so downstream crates can name connection types without
/// depending on `libsql` directly.
pub use libsql::Connection;
pub use libsql::Row;
pub use libsql::params;

pub use migrate::{
    MigrationSkew, connect, connect_and_migrate, connect_read_only, count_migrations,
    inspect_migrations, migrate, unix_now,
};
pub use query::count_where;
pub use repo::{NewTask, get_task, latest_task_update, list_tasks, seed_invariants};
pub use repo_coordination::{
    BarrierEnv, active_claim, add_dependency, barrier_input_fingerprint, claim_task,
    list_barrier_receipts, list_claims, list_dependencies, record_barrier, recover_claim,
    release_task, remove_dependency, task_readiness, transition_with_coordination_guards,
};
pub use repo_dora::{DoraSnapshotRow, NewDoraSnapshot, insert_dora_snapshot, list_dora_snapshots};
pub use repo_eval::{
    EvalRunIdentity, NewRunIdentity, NewSkillEvalDimRate, NewSkillEvalRun, RecordedRun,
    SkillEvalSummary, bless_grader_baseline, dim_rates_for_run, get_grader_baseline,
    get_lift_floor, get_skill_bar, insert_dim_rates, insert_skill_eval_run,
    insert_skill_eval_run_with_identity, latest_eval_run, list_grader_blesses,
    list_recorded_runs_page, list_skill_eval_runs, list_skill_eval_runs_page, max_pass_rate,
    raise_lift_floor, raise_skill_bar, record_eval_run, record_eval_run_with_identity,
    set_lift_floor, skill_eval_summary,
};
pub use repo_exec::{
    LatestSensorBeat, NewBeat, SensorOutcome, TimedSensorOutcome, bump_error_signature,
    get_error_signature, latest_sensor_beat, list_beats, list_beats_by_scope, list_beats_page,
    prune_beats, record_sensor_outcome, record_verify_batch, record_verify_batch_timed,
    struck_signatures, vacuum,
};
pub use repo_heuristic::{NewHeuristic, insert_heuristic, list_heuristics};
pub use repo_metrics::{SensorExecution, SensorStat, has_ok_beat, sensor_executions, sensor_stats};
pub use repo_scope::{clear_error_signatures, list_error_signatures, reset_error_signature};
pub use repo_sensors::{
    SensorBless, SensorFindings, insert_sensor_bless, list_sensor_blesses, list_sensor_findings,
    upsert_sensor_findings,
};
pub use repo_skill_eval::{
    NewSkillEval, insert_skill_eval, list_all_skill_evals, list_skill_evals,
};
pub use repo_trace::{
    NewTrace, TraceMatch, count_traces_for_task, find_traces, get_trace, insert_trace, list_traces,
    list_traces_for_task, list_traces_page,
};
pub use repo_workflow::{
    FreshTaskInputs, FreshTransition, OBSERVATION_ONLY_PREFIX, TaskGuardDecision, TaskGuardInput,
    TaskGuardVerdict, WorkflowEventRow, advance_subtask_with_event, canonical_payload, chain_hash,
    check_task_guards, count_tasks_without_added_event, insert_task_with_event,
    insert_task_with_guard_snapshot, list_all_events, list_events_ascending, observe_task_guards,
    transition_with_freshness, transition_with_guards, update_task_status_with_event,
};
pub use root::{db_path, find_harness_root};

/// Converts a page limit into the value bound to a `LIMIT` parameter.
///
/// `None` means "every row", which `SQLite` spells as a negative `LIMIT`: "If
/// the LIMIT expression evaluates to a negative value, then there is no upper
/// bound on the number of rows returned"
/// (<https://www.sqlite.org/lang_select.html>).
#[must_use]
pub fn bind_limit(limit: Option<u32>) -> i64 {
    limit.map_or(-1, i64::from)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    /// The unbounded case binds the negative limit `SQLite` documents, and a
    /// set limit binds its exact value.
    #[test]
    fn bind_limit_maps_none_to_the_unbounded_limit() {
        assert_eq!(super::bind_limit(None), -1);
        assert_eq!(super::bind_limit(Some(0)), 0);
        assert_eq!(super::bind_limit(Some(7)), 7);
    }
}
