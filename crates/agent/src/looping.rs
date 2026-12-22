//! The pure parts of the agent loop: its settings, stuck detection, and
//! measuring and summarising the conversation. The loop itself, the state
//! machine, is `turn/machine.rs`.

mod context;
mod prefix;
mod settings;
mod stuck;
#[cfg(test)]
mod summary_tests;

pub(crate) use context::{
    Estimator, RECENT_SAYINGS, ask_text, ask_text_with_usage, boundary_seq, percent, prompt_json,
    recent_user, render, summarize_with_usage,
};
pub(crate) use prefix::{may_be_same, starts_with_args};
pub(crate) use settings::{LoopSettings, Tuning};
pub(crate) use stuck::{
    Analysis, Stuck, Tracker, analysis_in_turn, analysis_request, hint_for, parse_analysis,
    written_analysis,
};
