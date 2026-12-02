//! One turn: the Bot's loop of steps, each a call to its models and the
//! tools they ask for, written into the event log.

mod args;
mod batch;
mod call;
mod context;
#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod crash_tests;
mod exec;
mod host;
#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod interject_tests;
#[cfg(test)]
mod loop_tests;
mod machine;
#[cfg(test)]
mod parallel_tests;
mod pause;
#[cfg(test)]
mod pause_tests;
mod record;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod secret_tests;
mod start;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vision_tests;

use std::sync::Arc;
use std::time::Instant;

use anybot_core::coded;
use anybot_provider::{ErrorKind, Message, Thinking, Usage};
use anybot_store::{BotModel, Thread};
use serde_json::{Value, json};
use tokio::sync::{oneshot, watch};

use crate::agent::{Active, Agent};
use crate::error::Result;
use crate::looping::{Estimator, LoopSettings, Tracker};
use crate::prompt::Files;
use crate::prompt::{GroupView, Replay, build_group_messages, build_messages_with};
use anybot_tools::Tool;

pub(crate) use pause::WAIT as PAUSE_WAIT;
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
    Bot {
        instructions: String,
    },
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
    /// Error kind to log for the call although it ended as an answer (an
    /// external agent was stopped for acting without asking).
    call_error: Option<&'static str>,
    /// The turn this one replaces, if it regenerates an answer.
    regenerates: Option<i64>,
    /// The Bot whose models, tools and settings are used.
    who: i64,
    base: Base,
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
    est: Estimator,
    /// The guess for the prompt of the current call, before correction.
    est_raw: u64,
    /// A summary being written in the background.
    summary: Option<oneshot::Receiver<context::Written>>,
    /// How many messages the last `step.prompt` event covered.
    logged: usize,
    /// The messages changed since, other than by adding to the end.
    prompt_dirty: bool,
    /// The step at which the last summary was put in place.
    summarized_at: u32,
    rescue: Rescue,
    /// Pictures are left out of requests.
    strip: bool,
    /// The stuck handling already tried a method by itself.
    auto_tried: bool,
    /// Words for the model that go after the next tool results.
    hints: Vec<String>,
}

fn thinking_of(s: &str) -> Thinking {
    match s {
        "fast" => Thinking::Fast,
        "balanced" => Thinking::Balanced,
        "deep" => Thinking::Deep,
        _ => Thinking::Auto,
    }
}

/// Short reason shown when a model is given up on, if its failure allows a
/// switch.
fn switch_reason(kind: ErrorKind) -> Option<String> {
    match kind {
        ErrorKind::AuthInvalid => Some(coded("reason_auth_invalid", &[])),
        ErrorKind::QuotaExceeded => Some(coded("reason_quota_exceeded", &[])),
        ErrorKind::Unreachable => Some(coded("reason_unreachable", &[])),
        ErrorKind::Temporary => Some(coded("reason_temporary", &[])),
        _ => None,
    }
}

fn ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn model_ref(m: &BotModel) -> Value {
    json!({ "provider_id": m.provider_id, "model": m.model })
}

/// The environment block of the prompt: today's date (UTC).
fn environment() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let text = anybot_tools::utc_text(secs);
    crate::words::environment(text.get(..10).unwrap_or(&text))
}

impl Turn<'_> {
    /// The model used now.
    fn model(&self) -> Option<&BotModel> {
        self.models.get(self.cur)
    }

    /// Build the messages again from the event log: the log is the truth, so
    /// this is how a summary, a collapse or another model takes effect.
    async fn reload(&mut self) -> Result<()> {
        let agent = self.agent;
        let mut history = agent.prompt_history(self.thread).await?;
        // The answer being replaced is not part of the conversation any more.
        let (old, thread_id) = (self.regenerates, self.thread.id);
        history.retain(|e| {
            let mine = e.data.turn_id == old && e.data.thread_id == Some(thread_id);
            !(mine && e.data.kind == "text.done")
        });
        let files = agent.load_files(&history).await?;
        self.messages = self.build_from(&history, &files);
        crate::prompt::add_viewed_note(&mut self.messages, &history);
        self.prompt_dirty = true;
        Ok(())
    }

    /// The messages of `history` as the model in use reads them.
    fn build_from(&self, history: &[anybot_store::Event], files: &Files) -> Vec<Message> {
        let env = environment();
        let model = self.model().map(|m| m.model.clone());
        let replay = Replay {
            model: model.as_deref(),
            env: Some(&env),
        };
        match &self.base {
            Base::Group {
                instructions,
                me,
                names,
            } => {
                let view = GroupView { me: *me, names };
                build_group_messages(instructions, history, &view, files, replay)
            }
            Base::Bot { instructions } => build_messages_with(instructions, history, files, replay),
        }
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
