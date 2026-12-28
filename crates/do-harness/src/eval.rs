//! Skill-eval runner for `do-harness eval`.

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod eval_tests;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod inputs_tests;
#[cfg(test)]
mod tests;

macro_rules! diag {
    ($format:expr, $($arg:tt)*) => {
        if $format == $crate::report::Format::Json {
            eprintln!($($arg)*);
        } else {
            println!($($arg)*);
        }
    };
}
pub(super) use diag;

mod agent;
mod agent_capture;
mod agent_isolation;
mod agent_isolation_probe;
mod agent_state;
mod bless;
mod compare;
mod drift;
mod fixture;
mod gate;
mod grading;
mod history;
mod identity;
mod lift;
mod opts;
mod orchestrator;
mod plan;
mod render;
mod resolution;
mod task;
mod trials;

pub use opts::{CompareRequest, EvalOpts, HistoryRequest, PlanRequest, RootSelection};
pub use orchestrator::run_eval;
