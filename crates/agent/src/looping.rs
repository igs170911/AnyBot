//! The pure parts of the agent loop: its settings, stuck detection, and
//! measuring and summarising the conversation. The loop itself, the state
//! machine, is `turn/machine.rs`.

mod context;
mod estimate;
mod prefix;
mod settings;
mod stuck;
#[cfg(test)]
mod summary_tests;

pub(crate) use context::{
    RECENT_SAYINGS, Style, Unwritten, boundary_seq, boundary_when, percent, prompt_json,
    recent_user, render, summarize,
};
pub(crate) use estimate::Estimator;
pub(crate) use prefix::{may_be_same, starts_with_args};
pub(crate) use settings::{LoopSettings, Tuning};
pub(crate) use stuck::{
    Analysis, Gave, Stuck, Tracker, analysis_in_turn, analysis_request, hint_for, parse_analysis,
    written_analysis,
};
