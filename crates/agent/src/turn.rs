//! One turn: the Bot's loop of steps, each a call to its models and the
//! tools they ask for, written into the event log.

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
mod loop_tests;
mod machine;
mod pause;
#[cfg(test)]
mod pause_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod secret_tests;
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
use crate::group::Voice;
use crate::looping::{Estimator, LoopSettings, Tracker};
use crate::prompt::Files;
use crate::prompt::{GroupView, Replay, build_group_messages, build_messages_with};
use anybot_tools::Tool;

pub(crate) use pause::WAIT as PAUSE_WAIT;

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

/// Run one turn of the thread to its end. In a group chat `voice` says which
/// member answers; the Bot's own instructions and models are used otherwise.
pub(crate) async fn run(
    agent: &Agent,
    thread: &Thread,
    active: &Active,
    voice: Option<&Voice>,
) -> Result<Outcome> {
    let db = agent.db();
    let id = db.next_turn_id(thread.id).await?;
    let who = voice.map_or(thread.bot_id, |v| v.member.id);
    let base = match voice {
        Some(v) => Base::Group {
            instructions: v.instructions(),
            me: v.member.id,
            names: v.names.clone(),
        },
        None => {
            let bot = db.get_bot(thread.bot_id).await?;
            Base::Bot {
                instructions: bot.map(|b| b.instructions).unwrap_or_default(),
            }
        }
    };
    let set = LoopSettings::load(db, who).await;
    let models = candidates(agent, db.get_bot_models(who).await?);
    // A group member answers with words only; its tools come later.
    let tools = if voice.is_some() {
        Vec::new()
    } else {
        agent.toolbox().offered(db, who).await
    };
    let mut turn = Turn {
        agent,
        thread,
        active,
        id,
        started: Instant::now(),
        messages: Vec::new(),
        stop: active.stop.subscribe(),
        text: String::new(),
        step_text: String::new(),
        step_calls: Vec::new(),
        step_think: Default::default(),
        output_started: false,
        usage: Usage::default(),
        total: Usage::default(),
        speaker: voice.map(|v| v.member.id),
        place: voice.map(|v| (v.nth, v.total)),
        outcome: Outcome::default(),
        call_error: None,
        regenerates: crate::agent::lock(&active.regen).take(),
        who,
        base,
        tracker: Tracker::new(set.stuck_count),
        allowed: set.max_steps,
        set,
        tools,
        models,
        cur: 0,
        step: 0,
        est: Estimator::default(),
        est_raw: 0,
        summary: None,
        logged: 0,
        prompt_dirty: true,
        summarized_at: 0,
        rescue: Rescue::default(),
        strip: false,
        auto_tried: false,
        hints: Vec::new(),
    };
    turn.reload().await?;
    let result = turn.go().await;
    db.touch_thread(thread.id).await?;
    result?;
    turn.outcome.text = std::mem::take(&mut turn.text);
    Ok(turn.outcome)
}

/// Models in rank order, leaving out the ones resting after a failure
/// (unless all of them are).
fn candidates(agent: &Agent, models: Vec<BotModel>) -> Vec<BotModel> {
    let ready: Vec<BotModel> = models
        .iter()
        .filter(|m| !agent.inner.cooldown.is_cooling(m.provider_id, &m.model))
        .cloned()
        .collect();
    if ready.is_empty() { models } else { ready }
}

impl Turn<'_> {
    async fn emit(&self, kind: &str, mut body: Value) -> Result<u64> {
        if let (Some(who), true) = (self.speaker, matches!(kind, "turn.started" | "text.done")) {
            body["speaker"] = json!(who);
        }
        if let (Some(old), "turn.started") = (self.regenerates, kind) {
            body["regenerates"] = json!(old);
        }
        if let (Some((nth, total)), "turn.started") = (self.place, kind) {
            body["nth"] = json!(nth);
            body["total"] = json!(total);
        }
        self.agent.note(self.thread, self.id, kind, body).await
    }

    /// An event that belongs to the current step.
    async fn emit_step(&self, kind: &str, body: Value) -> Result<u64> {
        let step = Some(self.step);
        self.agent
            .note_at(self.thread, self.id, step, kind, body)
            .await
    }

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

    /// How a model is called in notes: the model, then its service.
    async fn label(&self, m: &BotModel) -> String {
        match self.agent.db().get_provider(m.provider_id).await {
            Ok(Some(p)) => format!("{}・{}", m.model, p.name),
            _ => m.model.clone(),
        }
    }

    /// When the Bot answers with another model than its last answer used
    /// (the user changed it), say so beside the answer. Not in a group chat.
    /// Returns whether the model changed.
    async fn note_model_change(&self, first: &BotModel) -> Result<bool> {
        if self.speaker.is_some() {
            return Ok(false);
        }
        let history = self.agent.db().thread_history(self.thread.id).await?;
        let last = history.iter().rev().find_map(|e| {
            if e.data.kind != "turn.ended" {
                return None;
            }
            let b: Value = serde_json::from_str(&e.data.body).ok()?;
            Some((
                b.get("provider_id")?.as_i64()?,
                b.get("model")?.as_str()?.to_owned(),
            ))
        });
        let Some((provider_id, model)) = last else {
            return Ok(false);
        };
        if provider_id == first.provider_id && model == first.model {
            return Ok(false);
        }
        let was = BotModel {
            provider_id,
            model,
            ..first.clone()
        };
        let (to, from) = (self.label(first).await, self.label(&was).await);
        let text = coded("note_model_switched", &[("to", &to), ("from", &from)]);
        self.emit("turn.note", json!({ "text": text })).await?;
        Ok(true)
    }

    /// Names the conversation for external agents, which keep one running
    /// program per conversation (and per member in a group chat).
    fn session_key(&self) -> String {
        match self.speaker {
            Some(who) => format!("{}-{who}", self.thread.id),
            None => self.thread.id.to_string(),
        }
    }

    async fn finish(&self, reason: &str, m: &BotModel) -> Result<()> {
        let stopped = reason == "stopped";
        if !stopped || !self.text.is_empty() {
            let body = json!({
                "text": self.text,
                "final": self.step_text,
                "interrupted": stopped,
            });
            self.emit("text.done", body).await?;
        }
        let body = json!({
            "reason": reason,
            "usage": self.total,
            "steps": self.step,
            "duration_ms": ms(self.started),
            "provider_id": m.provider_id,
            "model": m.model,
        });
        self.emit("turn.ended", body).await?;
        Ok(())
    }

    async fn finish_failed(&self, error_kind: &str, message: &str) -> Result<()> {
        if !self.text.is_empty() {
            let body = json!({ "text": self.text, "final": self.step_text, "interrupted": true });
            self.emit("text.done", body).await?;
        }
        let body = json!({
            "reason": "failed",
            "error_kind": error_kind,
            "message": message,
            "usage": self.total,
            "steps": self.step,
            "duration_ms": ms(self.started),
        });
        self.emit("turn.ended", body).await?;
        Ok(())
    }
}
