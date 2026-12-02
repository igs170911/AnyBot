//! One turn: call the Bot's models in order, stream the answer into events.

#[cfg(test)]
mod tests;
#[cfg(test)]
mod vision_tests;

use std::time::Instant;

use anybot_provider::{ErrorKind, Event, Message, ProviderError, Request, Thinking, Usage, scrub};
use anybot_store::{BotModel, NewEvent, PlanReading, Thread};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::agent::{Active, Agent};
use crate::error::Result;
use crate::group::Voice;
use crate::prompt::{
    GroupView, build_group_messages, build_messages_with, rejects_images, without_images,
};

/// Most events taken from the stream in one go before writing.
const BATCH: usize = 64;

/// How one call to a model ended.
enum Ended {
    Done,
    Stopped,
    Failed(ProviderError),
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

struct Turn<'a> {
    agent: &'a Agent,
    thread: &'a Thread,
    id: i64,
    started: Instant,
    messages: Vec<Message>,
    stop: watch::Receiver<bool>,
    /// Text written so far.
    text: String,
    /// Whether anything of the answer has been shown, thinking included.
    output_started: bool,
    usage: Usage,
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
fn switch_reason(kind: ErrorKind) -> Option<&'static str> {
    match kind {
        ErrorKind::AuthInvalid => Some("金鑰不能用"),
        ErrorKind::QuotaExceeded => Some("額度用完了"),
        ErrorKind::Unreachable => Some("連不上服務"),
        ErrorKind::Temporary => Some("服務暫時沒空"),
        _ => None,
    }
}

fn ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn model_ref(m: &BotModel) -> Value {
    json!({ "provider_id": m.provider_id, "model": m.model })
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
    let mut turn = Turn {
        agent,
        thread,
        id,
        started: Instant::now(),
        messages: Vec::new(),
        stop: active.stop.subscribe(),
        text: String::new(),
        output_started: false,
        usage: Usage::default(),
        speaker: voice.map(|v| v.member.id),
        place: voice.map(|v| (v.nth, v.total)),
        outcome: Outcome::default(),
        call_error: None,
        regenerates: crate::agent::lock(&active.regen).take(),
    };
    let mut history = agent.prompt_history(thread).await?;
    // The answer being replaced is not part of the conversation any more.
    history.retain(|e| {
        let old = e.data.turn_id == turn.regenerates && e.data.thread_id == Some(thread.id);
        !(old && e.data.kind == "text.done")
    });
    let files = agent.load_files(&history).await?;
    turn.messages = match voice {
        Some(v) => {
            let view = GroupView {
                me: v.member.id,
                names: &v.names,
            };
            build_group_messages(&v.instructions(), &history, &view, &files)
        }
        None => {
            let bot = db.get_bot(thread.bot_id).await?;
            let instructions = bot.map(|b| b.instructions).unwrap_or_default();
            build_messages_with(&instructions, &history, &files)
        }
    };
    let models = db.get_bot_models(who).await?;
    let result = turn.go(candidates(agent, models)).await;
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

    async fn go(&mut self, models: Vec<BotModel>) -> Result<()> {
        let Some(first) = models.first() else {
            self.emit("turn.started", json!({})).await?;
            let e = ProviderError {
                kind: ErrorKind::Other,
                message: "這個 Bot 還沒有設定模型".into(),
            };
            return self.finish_failed("no_model", &e.message).await;
        };
        self.emit("turn.started", model_ref(first)).await?;
        self.note_model_change(first).await?;
        for (i, m) in models.iter().enumerate() {
            self.usage = Usage::default();
            let began = Instant::now();
            let ended = self.attempt(m).await?;
            let error_kind = match &ended {
                Ended::Failed(e) => Some(e.kind.name()),
                _ => self.call_error,
            };
            let said = match &ended {
                Ended::Failed(e) => Some(scrub(&e.message)),
                _ => None,
            };
            self.log_call(m, began, error_kind, said.as_deref()).await?;
            match ended {
                Ended::Done => {
                    self.outcome.done = true;
                    return self.finish("done", m).await;
                }
                Ended::Stopped => {
                    self.outcome.stopped = true;
                    return self.finish("stopped", m).await;
                }
                Ended::Failed(e) => {
                    let next = models.get(i + 1);
                    let reason = switch_reason(e.kind).filter(|_| !self.output_started);
                    let (Some(next), Some(reason)) = (next, reason) else {
                        return self.finish_failed(e.kind.name(), &e.message).await;
                    };
                    self.agent.inner.cooldown.put(m.provider_id, &m.model);
                    let (mut from, mut to) = (model_ref(m), model_ref(next));
                    from["label"] = json!(self.label(m).await);
                    to["label"] = json!(self.label(next).await);
                    let body = json!({ "from": from, "to": to, "reason": reason });
                    self.emit("model.switched", body).await?;
                }
            }
        }
        Ok(())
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
    async fn note_model_change(&self, first: &BotModel) -> Result<()> {
        if self.speaker.is_some() {
            return Ok(());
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
            return Ok(());
        };
        if provider_id == first.provider_id && model == first.model {
            return Ok(());
        }
        let was = BotModel {
            provider_id,
            model,
            ..first.clone()
        };
        let text = format!(
            "改用 {} 回答（上一個是 {}）",
            self.label(first).await,
            self.label(&was).await
        );
        self.emit("turn.note", json!({ "text": text })).await?;
        Ok(())
    }

    /// Names the conversation for external agents, which keep one running
    /// program per conversation (and per member in a group chat).
    fn session_key(&self) -> String {
        match self.speaker {
            Some(who) => format!("{}-{who}", self.thread.id),
            None => self.thread.id.to_string(),
        }
    }

    /// Call one model. A model that refuses pictures is asked again without
    /// them, and remembered: later calls to it leave pictures out at once.
    async fn attempt(&mut self, m: &BotModel) -> Result<Ended> {
        let db = self.agent.db();
        let known = db.is_no_vision(m.provider_id, &m.model).await?;
        let ended = self.attempt_once(m, known).await?;
        let Ended::Failed(e) = &ended else {
            return Ok(ended);
        };
        let pictures = self.messages.iter().any(Message::has_image);
        if known || !pictures || self.output_started || !rejects_images(e) {
            return Ok(ended);
        }
        db.mark_no_vision(m.provider_id, &m.model).await?;
        let note = "這個模型看不到圖，已改成不附圖再問一次";
        self.emit("turn.note", json!({ "text": note })).await?;
        self.usage = Usage::default();
        self.attempt_once(m, true).await
    }

    /// One call to the model, with or without the pictures.
    async fn attempt_once(&mut self, m: &BotModel, strip: bool) -> Result<Ended> {
        let messages = if strip {
            without_images(&self.messages)
        } else {
            self.messages.clone()
        };
        let req = Request {
            model: m.model.clone(),
            messages,
            tools: Vec::new(),
            thinking: thinking_of(&m.thinking),
            max_tokens: None,
            session: Some(self.session_key()),
        };
        let gateway = self.agent.inner.gateway.clone();
        let started = tokio::select! {
            biased;
            _ = self.stop.wait_for(|v| *v) => return Ok(Ended::Stopped),
            r = gateway.chat(m.provider_id, req) => r,
        };
        let mut rx = match started {
            Ok(rx) => rx,
            Err(e) => return Ok(Ended::Failed(e)),
        };
        loop {
            let first = tokio::select! {
                biased;
                _ = self.stop.wait_for(|v| *v) => return Ok(Ended::Stopped),
                e = rx.recv() => e,
            };
            let Some(first) = first else {
                return Ok(Ended::Done);
            };
            let mut batch = vec![first];
            while batch.len() < BATCH
                && let Ok(next) = rx.try_recv()
            {
                batch.push(next);
            }
            if let Some(end) = self.handle(batch, m.provider_id).await? {
                return Ok(end);
            }
        }
    }

    /// Write a batch of events; joins neighbouring text pieces into one
    /// event. Returns how the call ended, if this batch ended it.
    async fn handle(&mut self, batch: Vec<Event>, provider_id: i64) -> Result<Option<Ended>> {
        let mut pending = String::new();
        let mut lines = Vec::new();
        let mut end = None;
        for ev in batch {
            self.output_started |= ev.is_output();
            match ev {
                Event::TextDelta { text } => pending.push_str(&text),
                Event::Usage {
                    input,
                    output,
                    cache_read,
                    cache_write,
                } => {
                    self.usage = Usage {
                        input,
                        output,
                        cache_read,
                        cache_write,
                    };
                }
                Event::PlanUsage {
                    kind,
                    percent,
                    resets_at_ms,
                    status,
                } => {
                    let reading = PlanReading {
                        kind,
                        percent,
                        resets_at_ms,
                        status,
                    };
                    self.agent
                        .db()
                        .record_plan_usage(provider_id, reading)
                        .await?;
                }
                Event::Done { .. } => end = Some(Ended::Done),
                Event::Error { kind, message } => {
                    end = Some(Ended::Failed(ProviderError { kind, message }));
                }
                Event::Notice { .. } | Event::Note { .. } => lines.push(ev),
                Event::ThinkingDelta { .. }
                | Event::ThinkingSignature { .. }
                | Event::ToolCall { .. } => {}
            }
            if end.is_some() {
                break;
            }
        }
        self.write_text(pending).await?;
        for line in lines {
            self.write_line(line).await?;
        }
        Ok(end)
    }

    /// A line beside the answer: a note stays with this turn, a notice
    /// goes into the chat.
    async fn write_line(&mut self, ev: Event) -> Result<()> {
        match ev {
            Event::Note { text } => {
                self.emit("turn.note", json!({ "text": text })).await?;
            }
            Event::Notice { text } => {
                let mut e =
                    NewEvent::new("chat.notice", "bot", json!({ "text": text }).to_string());
                e.bot_id = Some(self.thread.bot_id);
                e.thread_id = Some(self.thread.id);
                self.agent.db().append(e).await?;
                self.call_error = Some("other");
            }
            _ => {}
        }
        Ok(())
    }

    async fn write_text(&mut self, text: String) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        self.emit("text.delta", json!({ "text": text })).await?;
        self.text.push_str(&text);
        Ok(())
    }

    async fn log_call(
        &self,
        m: &BotModel,
        began: Instant,
        error_kind: Option<&str>,
        said: Option<&str>,
    ) -> Result<()> {
        let u = self.usage;
        if let (Some(kind), Some(said)) = (error_kind, said) {
            let service = match self.agent.db().get_provider(m.provider_id).await {
                Ok(Some(p)) => p.name,
                _ => m.provider_id.to_string(),
            };
            eprintln!("模型呼叫失敗：{service} / {} / {kind} / {said}", m.model);
        }
        let body = json!({
            "provider_id": m.provider_id,
            "model": m.model,
            "input": u.input,
            "output": u.output,
            "cache_read": u.cache_read,
            "cache_write": u.cache_write,
            "duration_ms": ms(began),
            "error_kind": error_kind,
            "error_message": said,
        });
        self.emit("model.call", body).await?;
        Ok(())
    }

    async fn finish(&self, reason: &str, m: &BotModel) -> Result<()> {
        let stopped = reason == "stopped";
        if !stopped || !self.text.is_empty() {
            let body = json!({ "text": self.text, "interrupted": stopped });
            self.emit("text.done", body).await?;
        }
        let body = json!({
            "reason": reason,
            "usage": self.usage,
            "duration_ms": ms(self.started),
            "provider_id": m.provider_id,
            "model": m.model,
        });
        self.emit("turn.ended", body).await?;
        Ok(())
    }

    async fn finish_failed(&self, error_kind: &str, message: &str) -> Result<()> {
        if !self.text.is_empty() {
            let body = json!({ "text": self.text, "interrupted": true });
            self.emit("text.done", body).await?;
        }
        let body = json!({
            "reason": "failed",
            "error_kind": error_kind,
            "message": message,
            "usage": self.usage,
            "duration_ms": ms(self.started),
        });
        self.emit("turn.ended", body).await?;
        Ok(())
    }
}
