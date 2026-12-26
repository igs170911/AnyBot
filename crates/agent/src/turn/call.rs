//! One step's call to the model: streaming its answer into events, falling
//! back to the next model, and getting out of a conversation that is too long.

use std::time::Instant;

use anybot_provider::{
    DoneReason, Event, HostCall, HostLink, Message, ProviderError, Request, Thinking, Tool, Usage,
    scrub,
};
use anybot_store::{BotModel, NewEvent};
use serde_json::json;
use tokio::sync::mpsc;

use super::host::Hosted;
use super::{Call, Turn, effective_thinking, model_ref, ms, switch_reason};
use crate::error::Result;
use crate::prompt::rejects_images;

/// Most events taken from the stream in one go before writing.
const BATCH: usize = 64;

/// How one call to a model ended.
enum Ended {
    Done,
    Stopped,
    Failed(ProviderError),
}

/// What a call to an external agent waits for.
enum Next {
    /// The agent asks something of AnyBot.
    Host(HostCall),
    /// The stream gave an event, or ended.
    Event(Option<Event>),
}

/// How a step's model call ended.
pub(super) enum ModelEnd {
    /// The model finished; the step's words and calls are in the turn.
    Finished,
    /// The user stopped it.
    Stopped,
    /// No model could answer.
    Failed(ProviderError),
}

impl Turn<'_> {
    /// The tool definitions the model is shown, sorted by name so the prompt
    /// prefix stays stable across steps for provider prefix caching (T-4, INV-tool-7).
    pub(super) fn tool_defs(&self) -> Vec<Tool> {
        let mut defs: Vec<Tool> = self
            .tools
            .iter()
            .map(|t| Tool {
                name: t.name().to_owned(),
                description: t.description().to_owned(),
                parameters: t.schema(),
            })
            .collect();
        defs.sort_by(|a, b| a.name.cmp(&b.name));
        defs
    }

    /// Ask the models in order until one answers: the one in use first, and
    /// the next whenever it fails before showing anything.
    pub(super) async fn call_models(&mut self) -> Result<ModelEnd> {
        loop {
            let Some(m) = self.model().cloned() else {
                return Ok(ModelEnd::Failed(ProviderError {
                    kind: anybot_provider::ErrorKind::Other,
                    message: anybot_core::coded("no_model", &[]),
                }));
            };
            self.usage = Usage::default();
            self.est.said = None;
            let began = Instant::now();
            let ended = self.attempt(&m).await?;
            let error_kind = match &ended {
                Ended::Failed(e) => Some(e.kind.name()),
                _ => self.call_error,
            };
            let said = match &ended {
                Ended::Failed(e) => Some(scrub(&e.message)),
                _ => None,
            };
            self.log_call(&m, began, error_kind, said.as_deref())
                .await?;
            self.add_usage();
            match ended {
                Ended::Done => return Ok(ModelEnd::Finished),
                Ended::Stopped => return Ok(ModelEnd::Stopped),
                Ended::Failed(e) => {
                    if self.too_long(&e).await? {
                        continue;
                    }
                    let next = self.models.get(self.cur + 1).cloned();
                    let reason = switch_reason(e.kind).filter(|_| !self.output_started);
                    let (Some(next), Some(reason)) = (next, reason) else {
                        return Ok(ModelEnd::Failed(e));
                    };
                    self.agent.inner.cooldown.put(m.provider_id, &m.model);
                    let (mut from, mut to) = (model_ref(&m), model_ref(&next));
                    from["label"] = json!(self.label(&m).await);
                    to["label"] = json!(self.label(&next).await);
                    let body = json!({ "from": from, "to": to, "reason": reason });
                    self.emit("model.switched", body).await?;
                    self.cur += 1;
                    self.est = crate::looping::Estimator::default();
                    let tuning = self.agent.tuning();
                    self.set = self.set.clone().for_next_model(tuning, &next.model);
                    // the next model has read none of this (no cache to keep), so old
                    // results are collapsed as in a new turn (FR-loop-15); it may
                    // not take the last one's thinking back either
                    if !self.collapse_old().await? {
                        self.reload().await?;
                    }
                }
            }
        }
    }

    /// Add the finished call's counts to the turn's, and learn how the
    /// service counts compared with the guess.
    fn add_usage(&mut self) {
        let (t, u) = (&mut self.total, self.usage);
        t.input += u.input;
        t.output += u.output;
        t.cache_read += u.cache_read;
        t.cache_write += u.cache_write;
        self.est.learn(self.est_raw, u.input_total());
    }

    /// Call one model. A model that refuses pictures is asked again without
    /// them, and remembered: later calls to it leave pictures out at once.
    /// What the pictures show is told by another model of the Bot that can see (#586).
    async fn attempt(&mut self, m: &BotModel) -> Result<Ended> {
        let db = self.agent.db();
        let known = db.is_no_vision(m.provider_id, &m.model).await?;
        let first = self.as_read_by(m).await?;
        let ended = self.attempt_once(m, first).await?;
        let Ended::Failed(e) = &ended else {
            return Ok(ended);
        };
        let pictures = self.messages.iter().any(Message::has_image);
        if known || !pictures || self.output_started || !rejects_images(e) {
            return Ok(ended);
        }
        db.mark_no_vision(m.provider_id, &m.model).await?;
        let seeing = self.seeing_messages(m).await?;
        if seeing.wanted && !seeing.got {
            let note = anybot_core::coded("note_no_vision_add", &[]);
            self.emit("turn.note", json!({ "text": note })).await?;
        } else if !seeing.wanted {
            let note = anybot_core::coded("note_no_vision", &[]);
            self.emit("turn.note", json!({ "text": note })).await?;
        }
        if self.usage != Usage::default() {
            self.add_usage();
        }
        self.usage = Usage::default();
        self.attempt_once(m, seeing.messages).await
    }

    /// One call to the model with these messages. What an external agent was
    /// allowed to do and never reported is unknown once the attempt is over.
    async fn attempt_once(&mut self, m: &BotModel, messages: Vec<Message>) -> Result<Ended> {
        let (link, mut host_rx) = HostLink::new();
        self.early.reset();
        let ended = self.attempt_inner(m, messages, link, &mut host_rx).await;
        self.report_queued(&mut host_rx).await?;
        self.close_unseen().await?;
        if let Ok(e) = &ended {
            // a call started while it was written, whose end never came
            self.early_end(matches!(e, Ended::Done)).await?;
        }
        ended
    }

    /// The conversation as `m` is given it: without the pictures it cannot take.
    pub(super) async fn as_read_by(&mut self, m: &BotModel) -> Result<Vec<Message>> {
        let db = self.agent.db();
        Ok(if self.strip {
            crate::prompt::without_images(&self.messages)
        } else if db.is_no_vision(m.provider_id, &m.model).await? {
            self.seeing_messages(m).await?.messages
        } else {
            self.messages.clone()
        })
    }

    /// How hard `m` thinks in this turn.
    pub(super) fn thinking(&self, m: &BotModel) -> Thinking {
        effective_thinking(
            &m.thinking,
            self.mode,
            self.goal.bail_pivots > 0,
            matches!(self.base, super::Base::Bot(_, true)),
        )
    }

    /// The Bot's work folder: where an external agent is asked to work.
    async fn work_folder(&self) -> Option<std::path::PathBuf> {
        let home = std::env::home_dir()?;
        Some(
            anybot_tools::paths::work_dir(self.agent.db(), self.who, Some(self.thread.id), &home)
                .await,
        )
    }

    async fn attempt_inner(
        &mut self,
        m: &BotModel,
        messages: Vec<Message>,
        link: HostLink,
        host_rx: &mut mpsc::Receiver<HostCall>,
    ) -> Result<Ended> {
        let cwd = self.work_folder().await;
        let req = Request {
            model: m.model.clone(),
            command: self.agent_command(&messages),
            messages,
            tools: self.tool_defs(),
            thinking: self.thinking(m),
            // No limit here on purpose (#686): the OpenAI-compatible and Claude
            // adapters cap every call themselves (`OUTPUT_CAP`) and the turn
            // continues an answer cut by it. ACP (external) agents manage
            // their own limits; nothing is sent to them.
            max_tokens: None,
            session: Some(self.session_key()),
            host: Some(link),
            cwd,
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
        let mut stop = self.stop.clone();
        let mut host_open = true;
        loop {
            let next = tokio::select! {
                biased;
                _ = stop.wait_for(|v| *v) => return Ok(Ended::Stopped),
                call = host_rx.recv(), if host_open => match call {
                    Some(call) => Next::Host(call),
                    None => {
                        host_open = false;
                        continue;
                    }
                },
                e = rx.recv() => Next::Event(e),
            };
            let first = match next {
                Next::Event(Some(first)) => first,
                Next::Event(None) => return Ok(Ended::Done),
                Next::Host(call) => {
                    if let Some(end) = self.serve_host_call(call, &mut rx, m.provider_id).await? {
                        return Ok(end);
                    }
                    continue;
                }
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

    /// Serve one thing the agent asked for. Returns how the call ended, if
    /// it ended it.
    async fn serve_host_call(
        &mut self,
        call: HostCall,
        rx: &mut tokio::sync::mpsc::Receiver<Event>,
        provider_id: i64,
    ) -> Result<Option<Ended>> {
        // what the agent said before asking comes first; a settle is not a
        // question, and the agent's stream may already hold its end
        if !matches!(call, HostCall::Settled { .. }) {
            let mut said = Vec::new();
            while let Ok(ev) = rx.try_recv() {
                said.push(ev);
            }
            if let Some(end) = self.handle(said, provider_id).await? {
                return Ok(Some(end));
            }
        }
        Ok(match self.serve_host(call).await? {
            Hosted::Go => None,
            Hosted::Over => Some(Ended::Stopped),
        })
    }

    /// Write a batch of events; joins neighbouring text pieces into one
    /// event. Returns how the call ended, if this batch ended it.
    async fn handle(&mut self, batch: Vec<Event>, provider_id: i64) -> Result<Option<Ended>> {
        let mut pending = String::new();
        let mut lines = Vec::new();
        let mut end = None;
        let mut cut = None;
        for ev in batch {
            self.output_started |= ev.is_output();
            match ev {
                Event::TextDelta { text } => pending.push_str(&text),
                Event::ThinkingDelta { text } => self.step_think.0.push_str(&text),
                Event::ThinkingSignature { signature } => self.step_think.1 = signature,
                // Pieces of a call still being written: the first call of the step may start now (early.rs);
                // the whole call comes later in `ToolCall`.
                Event::ToolArgsDelta { id, name, delta } => {
                    self.early_delta(&id, &name, &delta).await?;
                }
                Event::ToolCall {
                    id,
                    name,
                    args_json,
                } => {
                    self.early_complete(&id, &args_json);
                    self.step_calls.push(Call {
                        id,
                        name,
                        args_json,
                    });
                }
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
                Event::ContextUsage { used, size } => self.est.said = Some((used, size)),
                Event::PlanUsage {
                    kind,
                    percent,
                    resets_at_ms,
                    status,
                } => {
                    let reading = anybot_store::PlanReading {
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
                Event::Done { reason } => {
                    cut = Some(reason == DoneReason::Length);
                    end = Some(Ended::Done);
                }
                Event::Error { kind, message } => {
                    end = Some(Ended::Failed(ProviderError { kind, message }));
                }
                Event::Notice { .. } | Event::Note { .. } => lines.push(ev),
            }
            if end.is_some() {
                break;
            }
        }
        self.write_text(pending).await?;
        if let Some(c) = cut {
            self.cut.0 = c;
        }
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

    /// Show a piece of the answer. A step after the first starts a new paragraph.
    async fn write_text(&mut self, text: String) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        // an answer cut at the output limit goes on where it stopped (#292)
        let gap = self.step_text.is_empty()
            && !self.text.is_empty()
            && !self.text.ends_with('\n')
            && !self.cut.0;
        let shown = if gap {
            format!("\n\n{text}")
        } else {
            text.clone()
        };
        self.step_text.push_str(&text);
        self.show(&shown).await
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
            eprintln!(
                "model call failed: {service} / {} / {kind} / {said}",
                m.model
            );
        }
        let mut body = json!({
            "provider_id": m.provider_id,
            "model": m.model,
            "input": u.input,
            "output": u.output,
            "cache_read": u.cache_read,
            "cache_write": u.cache_write,
            "est_input": self.est_raw,
            "duration_ms": ms(began),
            "error_kind": error_kind,
            "error_message": said,
        });
        if let Some((used, size)) = self.est.said {
            body["context_used"] = json!(used);
            body["context_window"] = json!(size);
        }
        self.emit_step("model.call", body).await?;
        Ok(())
    }
}
