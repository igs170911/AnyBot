//! One turn: the Bot's loop of steps, each a call to its models and the
//! tools they ask for, written into the event log.

mod args;
mod batch;
#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod bug_flows_tests;
mod call;
#[cfg(test)]
mod call_tests;
mod carry;
#[cfg(test)]
mod carry_tests;
mod context;
#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod crash_tests;
#[cfg(test)]
mod cut_tests;
mod describe;
#[cfg(test)]
mod describe_real_tests;
#[cfg(test)]
mod describe_tests;
mod early;
mod exec;
#[cfg(test)]
mod exec_tests;
mod footprint;
mod go_on;
mod goal_end;
mod host;
#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod husky_tests;
#[cfg(test)]
mod interject_tests;
#[cfg(test)]
mod loop_tests;
mod machine;
#[cfg(test)]
mod machine_call_tests;
#[cfg(test)]
mod machine_tests;
mod mention;
mod model_use;
#[cfg(test)]
mod own_tools_tests;
mod pause;
#[cfg(test)]
mod pause_tests;
mod place;
mod plan;
#[cfg(test)]
mod plan_tests;
mod prompt_log;
mod rebuild;
mod record;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod refusal_tests;
mod reply;
#[cfg(test)]
mod reply_tests;
#[cfg(test)]
mod secret_tests;
#[cfg(test)]
mod shots_tests;
mod start;
mod step_log;
#[cfg(test)]
mod tests;
mod verify;
mod verify_look;
#[cfg(test)]
mod verify_tests;
#[cfg(test)]
mod vision_tests;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use anybot_provider::{Message, Usage};
use anybot_store::{BotModel, Thread};
use tokio::sync::watch;

use crate::agent::{Active, Agent};
use crate::looping::{Estimator, LoopSettings, Tracker};
use anybot_tools::Tool;

pub(crate) use context::{Coming, collapse_end};
use model_use::{effective_thinking, model_ref, ms, switch_reason};
pub(crate) use pause::WAIT as PAUSE_WAIT;
pub(crate) use prompt_log::Logged;
pub(crate) use start::run;

/// A tool call the model asked for.
#[derive(Debug, Clone)]
pub(crate) struct Call {
    pub id: String,
    pub name: String,
    pub args_json: String,
}

/// How a turn ended, for the group round that ran it.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    /// What was answered.
    pub text: String,
    /// Whether the answer is complete (not stopped, not failed).
    pub done: bool,
    /// Whether the user stopped it.
    pub stopped: bool,
}

/// What the messages are built from again whenever the conversation changes.
enum Base {
    Bot(String, bool),
    Group {
        instructions: String,
        me: i64,
        names: Vec<(i64, String)>,
    },
}

/// Which ways out of a conversation that is too long were tried (FR-loop-14).
#[derive(Default)]
struct Rescue {
    images: bool,
    collapse: bool,
    summary: bool,
    all: bool,
}

struct Turn<'a> {
    agent: &'a Agent,
    thread: &'a Thread,
    active: &'a Active,
    id: i64,
    started: Instant,
    messages: Vec<Message>,
    stop: watch::Receiver<bool>,
    /// Text written so far, every step's.
    text: String,
    /// The current step's words.
    step_text: String,
    /// The tools the current step asked for.
    step_calls: Vec<Call>,
    /// The current step's reasoning and its signature.
    step_think: (String, String),
    /// Whether anything of this step's answer has been shown, thinking included.
    output_started: bool,
    /// Counts of the call in progress, and of the whole turn.
    usage: Usage,
    total: Usage,
    /// The group member answering, in a group chat.
    speaker: Option<i64>,
    /// Place in the round, as `(nth, total)`.
    place: Option<(usize, usize)>,
    outcome: Outcome,
    /// Calls an external agent was allowed to make, by call id, whose result it has not reported yet.
    awaiting: BTreeMap<String, (Call, Instant)>,
    /// Error kind to log for the call although it ended as an answer (an
    /// external agent was stopped for acting without asking).
    call_error: Option<&'static str>,
    /// The turn this one replaces, if it regenerates an answer.
    regenerates: Option<i64>,
    /// The Bot whose models, tools and settings are used.
    who: i64,
    base: Base,
    /// The skill list of the prompt, worked out when the turn starts.
    skills: String,
    /// The notes that are always in the prompt, read when the turn started so the prompt stays the same all turn (NFR-mem-7).
    memory: String,
    /// The Bots this one may ask for help, listed in the prompt (empty when it cannot ask), and the section on what is switched off for it.
    bots: String,
    closed: String,
    /// The section on the project the conversation works in; empty when it has none.
    project: String,
    /// The time zone of the Bot's "today", read when the turn started (FR-set-14).
    zone: anybot_core::Zone,
    set: LoopSettings,
    /// The tools offered to the model.
    tools: Vec<Arc<dyn Tool>>,
    models: Vec<BotModel>,
    /// The model in use: an index of `models`.
    cur: usize,
    step: u32,
    /// Steps allowed so far; the pause card adds another round.
    allowed: u32,
    tracker: Tracker,
    steps: std::sync::Mutex<step_log::StepLog>,
    est: Estimator,
    /// The guess for the prompt of the current call, before correction.
    est_raw: u64,
    /// A summary being written in the background.
    summary: Option<Coming>,
    /// The messages the last `step.prompt` event covered, as written.
    sent: Vec<serde_json::Value>,
    /// The messages changed since, other than by adding to the end.
    prompt_dirty: bool,
    /// The step at which the last summary of this turn was put in place (or failed).
    summarized_at: Option<u32>,
    rescue: Rescue,
    /// Pictures are left out of requests.
    strip: bool,
    /// Words for the model that go after the next tool results.
    hints: Vec<String>,
    /// The rules that run on the answer before it is sent.
    replies: reply::Replies,
    /// The last call stopped at the output limit, and how often the answer went on after it (#292).
    cut: (bool, u32),
    /// How many times the model was told to go on after stopping with work left.
    go_on: u32,
    /// What the turn keeps about its goal (/goal, /check).
    goal: goal_end::GoalRun,
    /// Calls the first step makes instead of asking the model: the Bots the user @-named (#449 9.2).
    forced: Vec<Call>,
    /// The kind of turn the person's message started (/plan, its approval, /check).
    mode: crate::goal::mode::Mode,
    /// The first call of the step, started while the model writes it.
    early: early::Early,
}

impl Turn<'_> {
    /// The model used now.
    fn model(&self) -> Option<&BotModel> {
        self.models.get(self.cur)
    }

    /// Names the conversation for external agents, which keep one running
    /// program per conversation (and per member in a group chat).
    fn session_key(&self) -> String {
        match self.speaker {
            Some(who) => format!("{}-{who}", self.thread.id),
            None => self.thread.id.to_string(),
        }
    }
}
