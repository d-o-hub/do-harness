//! Schema contracts and executable invariants for the do-harness.
//!
//! These types make invalid states unrepresentable: decision headers, HTN
//! planning structures, event-sourcing contracts, and persisted execution
//! records are enforced by the type system rather than by prose in
//! architecture documents.

#![forbid(unsafe_code)]

pub mod beat;
pub mod chain;
pub mod coordination;
pub mod decision;
pub mod error_signature;
pub mod eval_dim;
pub mod eval_run;
pub mod event;
pub mod heuristic;
pub mod htn;
pub mod scope;
pub mod skill_eval;
pub mod task;
pub mod trace;
pub mod workflow;

pub use beat::{Beat, BeatStatus, BeatStatusParseError, BeatType, BeatTypeParseError};
pub use chain::{canonical_payload, canonical_value, chain_hash};
pub use coordination::{
    BarrierPredecessor, BarrierReceipt, ReadinessBlocker, TaskClaimRecord, TaskDependencyEdge,
    TaskReadiness,
};
pub use decision::{DecisionHeader, ParseInvariantsError, parse_invariants_json};
pub use error_signature::ErrorSignature;
pub use eval_dim::{EvalDim, EvalDimParseError};
pub use eval_run::{
    EvalMode, EvalModeParseError, GraderBaseline, SkillEvalBless, SkillEvalDimRate, SkillEvalRun,
};
pub use event::{Command, DomainEvent, Projection};
pub use heuristic::Heuristic;
pub use htn::{Method, Precondition, Subtask, TaskState, TaskStateParseError};
pub use scope::{BeatScope, BeatScopeMismatch, BeatScopeParseError, GLOBAL_SCOPE_KEY};
pub use skill_eval::SkillEval;
pub use task::TaskRecord;
pub use trace::Trace;
pub use workflow::{
    AddTask, AdvanceTask, CompleteTask, FailTask, TaskAdded, TaskAdvanced, TaskBoard,
    TaskCompleted, TaskFailed, WorkflowEvent,
};
