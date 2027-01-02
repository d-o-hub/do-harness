//! `task_action` split out of `crates/do-harness/src/cli/actions.rs` to keep that file under the 500-line ceiling.
use std::path::PathBuf;

use clap::{Subcommand, ValueHint};

use crate::report::Format;

/// Available task-state actions.
#[derive(Debug, Subcommand)]
pub enum TaskAction {
    /// Print the deterministic readiness projection (read-only, #753).
    Ready {
        /// Task id; omit to report every task in stable id order.
        #[arg(value_name = "ID")]
        id: Option<i64>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
        /// Integrated revision the barrier evidence must be bound to;
        /// defaults to the workspace HEAD.
        #[arg(long, value_name = "SHA")]
        revision: Option<String>,
    },
    /// Atomically claim a task for one worker (cooperative, opt-in).
    Claim {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
        /// Opaque worker identity (session id, host, or human-chosen name).
        #[arg(long)]
        owner: String,
        /// Declared write scope (path glob). Conservative hint: claims with
        /// overlapping or undeclared scopes are refused while another claim
        /// is active.
        #[arg(long, value_name = "GLOB")]
        scope: Option<String>,
        /// Integrated revision the barrier evidence must be bound to;
        /// defaults to the workspace HEAD.
        #[arg(long, value_name = "SHA")]
        revision: Option<String>,
    },
    /// Release the caller's own claim with its fencing token.
    Release {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
        /// Opaque claim token printed by `task claim`.
        #[arg(long, value_name = "TOKEN")]
        claim: String,
    },
    /// Explicitly recover an abandoned claim; the old token becomes stale.
    Recover {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
    },
    /// List claims, active first, in stable task order.
    Claims {
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
    },
    /// Manage dependency edges between tasks.
    #[command(subcommand)]
    Dep(DepAction),
    /// Record an integration barrier receipt after combined predecessor
    /// work was verified in the integration checkout.
    Barrier {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
        /// Exact integrated revision the verification ran against.
        #[arg(long, value_name = "SHA")]
        revision: String,
        /// Accepted predecessor revision, `<task-id>=<revision>`. Repeatable.
        #[arg(long = "predecessor", value_name = "ID=SHA")]
        predecessors: Vec<String>,
    },
    /// Write the task list to plans/tasks.json or specified output.
    Export {
        /// Output file path or - for stdout.
        #[arg(long, short, value_hint = ValueHint::FilePath, value_name = "FILE")]
        output: Option<PathBuf>,
        /// Write directly to stdout instead of file.
        #[arg(long)]
        stdout: bool,
        /// Output format (json/text).
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
    },
    /// Validate plans/tasks.json against the state database.
    Import {
        /// Snapshot file (defaults to plans/tasks.json under the root).
        #[arg(long, value_hint = ValueHint::FilePath, value_name = "FILE")]
        file: Option<PathBuf>,
        /// Exit non-zero when the snapshot and database drift.
        #[arg(long)]
        check: bool,
    },
    /// Print tasks from the state database.
    List {
        /// Filter tasks by status (pending, `in_progress`, completed, failed).
        #[arg(long)]
        status: Option<String>,
        /// Filter tasks by method name.
        #[arg(long)]
        method: Option<String>,
        /// Filter tasks by parent ID.
        #[arg(long, value_name = "ID")]
        parent: Option<i64>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Show details for a specific task.
    Show {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Assemble a bounded, read-only resume context for a task.
    Context {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Maximum rendered bytes; task identity and the next action always
        /// survive, so a very small budget is a floor, not a truncation.
        #[arg(
            long,
            default_value_t = crate::task::context::DEFAULT_MAX_BYTES,
            value_name = "N"
        )]
        max_bytes: usize,
        /// Opt-in obsolete-assignment detection (#744): compare the task's
        /// declared paths at a planning revision against a target revision.
        /// Format: `<planning-sha>:<target-sha>:<path1,path2,...>`. Read-only;
        /// only exact evidence still valid at the target justifies a skip.
        #[arg(long, value_name = "PLAN:TARGET:PATHS")]
        dispatch_check: Option<String>,
        /// Opt-in incremental skill context (#890): a prior context scope
        /// (repository, task, worktree, policy) the caller still holds.
        /// Unchanged skill references are omitted; changed or unknown ones
        /// are always included. Format: `<repo>:<task-id>:<worktree>:<policy>`.
        #[arg(long, value_name = "SCOPE")]
        prior_context: Option<String>,
        /// Opt-in advisory recommendation fixture (#890): a local JSON file
        /// with `scope` and `hint` fields. Advisory provenance is shown
        /// separately; suggestions are never executed.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        advisory_file: Option<PathBuf>,
        /// Opt-in peer findings summary (#890 optional): a local JSON file
        /// with redacted peer findings. Detail reads are caller-requested.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        peer_summary: Option<PathBuf>,
    },
    /// Add a task in `pending` state.
    Add {
        /// Human-readable task title.
        title: String,
        /// Name of the HTN method this task follows (defined in plans/methods.json).
        #[arg(long, help = "Name of HTN method defined in plans/methods.json")]
        method: Option<String>,
        /// Parent task id.
        #[arg(long, value_name = "ID")]
        parent: Option<i64>,
        /// Recorded precondition guard.
        #[arg(long)]
        precondition: Option<String>,
    },
    /// Advance the task's subtask pointer.
    Advance {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
        /// Claim token; required when the task is actively claimed.
        #[arg(long, value_name = "TOKEN")]
        claim: Option<String>,
        /// Perform dry run without state changes.
        #[arg(long)]
        dry_run: bool,
    },
    /// Mark a task done once its sensor-gated subtasks have passed.
    Done {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
        /// Claim token; required when the task is actively claimed.
        #[arg(long, value_name = "TOKEN")]
        claim: Option<String>,
        /// Perform dry run without state changes.
        #[arg(long)]
        dry_run: bool,
    },
    /// Mark a task failed.
    Fail {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
    },
    /// Remove or cancel a task.
    Remove {
        /// Task id.
        #[arg(value_name = "ID")]
        id: i64,
    },
}

/// Dependency-edge actions for `task dep`.
#[derive(Debug, Subcommand)]
pub enum DepAction {
    /// Declare that a task must not start before another task is done.
    Add {
        /// Task id that waits.
        #[arg(value_name = "ID")]
        id: i64,
        /// Predecessor task id.
        #[arg(long, value_name = "ID")]
        on: i64,
        /// Require an integration barrier receipt: combined predecessor work
        /// must be verified in the integration checkout before this task
        /// may start or complete.
        #[arg(long)]
        barrier: bool,
    },
    /// Remove a dependency edge.
    Remove {
        /// Task id that waits.
        #[arg(value_name = "ID")]
        id: i64,
        /// Predecessor task id.
        #[arg(long, value_name = "ID")]
        on: i64,
    },
    /// List every dependency edge in stable order.
    List {
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
    },
}
