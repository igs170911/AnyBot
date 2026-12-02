//! The loop as a state machine (NFR-loop-7). Every moment of a turn is one
//! [`Phase`]; each handler does its work and names the next phase.
//!
//! ```text
//! Prepare ─▶ Model ─▶ Tools ─▶ Review ─▶ Prepare …
//!    │         │                 │
//!    ▼         ▼                 ▼
//!  Paused    End               Paused      (step limit, stuck)
//! ```

use anybot_provider::{Message, Part, Role};
use serde_json::json;

use super::call::ModelEnd;
use super::pause::Pause;
use super::{Call, Turn, model_ref};
use crate::error::Result;
use crate::looping::prompt_json;

/// What the turn is doing now.
pub(super) enum Phase {
    /// Check the limits and the length, then write the step's prompt.
    Prepare,
    /// The model is answering.
    Model,
    /// The tools the model asked for are run, one at a time.
    Tools(Vec<Call>),
    /// A step is over: its results go to the model, interjections are read.
    Review(Vec<Part>),
    /// Waiting for the user at a card.
    Paused(Pause),
    /// Over.
    End(End),
}

/// How a turn ends.
pub(super) enum End {
    /// The model answered without asking for tools.
    Done,
    /// The user stopped it.
    Stopped,
    /// Nobody answered a card in time; the turn is closed quietly.
    TimedOut,
    /// It cannot go on: the error kind and a message for the user.
    Failed(String, String),
}

/// Said when even a summary does not make the conversation fit.
pub(super) const TOO_LONG: &str = "too_long_final";

impl Turn<'_> {
    /// Run the turn from its start to its end.
    pub(super) async fn go(&mut self) -> Result<()> {
        let Some(first) = self.models.first().cloned() else {
            self.emit("turn.started", json!({})).await?;
            return self
                .finish_failed("no_model", &anybot_core::coded("no_model", &[]))
                .await;
        };
        self.emit("turn.started", model_ref(&first)).await?;
        // After a model change the old tool results are collapsed first (FR-loop-15).
        if self.note_model_change(&first).await? && self.collapse_old().await? {
            self.reload().await?;
        }
        let mut phase = Phase::Prepare;
        loop {
            phase = match phase {
                Phase::Prepare => self.prepare().await?,
                Phase::Model => self.model_step().await?,
                Phase::Tools(calls) => self.run_tools(calls).await?,
                Phase::Review(results) => self.review(results).await?,
                Phase::Paused(p) => self.pause(p).await?,
                Phase::End(end) => return self.end(end).await,
            };
        }
    }

    /// Before a step: stop, the step limit, the length of the conversation;
    /// then the step's full prompt goes into the activity log (FR-loop-3).
    async fn prepare(&mut self) -> Result<Phase> {
        if *self.stop.borrow() {
            return Ok(Phase::End(End::Stopped));
        }
        if self.step >= self.allowed {
            return Ok(Phase::Paused(Pause::Limit));
        }
        if let Some(end) = self.manage_context().await? {
            return Ok(Phase::End(end));
        }
        self.step += 1;
        self.step_text.clear();
        self.step_calls.clear();
        self.step_think = Default::default();
        self.output_started = false;
        let defs = self.tool_defs();
        self.est_raw = crate::looping::Estimator::raw(&self.messages, &defs);
        let mut body = json!({
            "step": self.step,
            "model": self.model().map(|m| m.model.clone()),
            "provider_id": self.model().map(|m| m.provider_id),
            "est_tokens": self.est_raw,
            "tools": defs.iter().map(|t| t.name.clone()).collect::<Vec<_>>(),
        });
        // A prompt that only grew since the last step is written as what was
        // added: the log stays small, and `Agent::step_prompt` puts it back together.
        if self.prompt_dirty || self.step == 1 {
            body["messages"] = prompt_json(&self.messages);
        } else {
            body["messages"] = prompt_json(self.messages.get(self.logged..).unwrap_or_default());
            body["after"] = json!({ "step": self.step - 1, "len": self.logged });
        }
        self.logged = self.messages.len();
        self.prompt_dirty = false;
        self.emit_step("step.prompt", body).await?;
        Ok(Phase::Model)
    }

    /// The model answers; either that is the end, or tools were asked for.
    async fn model_step(&mut self) -> Result<Phase> {
        Ok(match self.call_models().await? {
            ModelEnd::Stopped => Phase::End(End::Stopped),
            ModelEnd::Failed(e) => {
                let message = if e.kind == anybot_provider::ErrorKind::ContextTooLong {
                    anybot_core::coded(TOO_LONG, &[])
                } else {
                    e.message
                };
                Phase::End(End::Failed(e.kind.name().to_owned(), message))
            }
            ModelEnd::Finished if self.step_calls.is_empty() => {
                // a message the user sent meanwhile is answered in this turn (#292)
                if self
                    .active
                    .in_loop
                    .load(std::sync::atomic::Ordering::Relaxed)
                    && self.interjection_waits().await?
                {
                    self.record_step().await?;
                    Phase::Review(Vec::new())
                } else {
                    Phase::End(End::Done)
                }
            }
            ModelEnd::Finished => {
                self.record_step().await?;
                Phase::Tools(self.step_calls.clone())
            }
        })
    }

    /// Write what the model said in a step that asked for tools, and add it
    /// to the conversation the next step sends.
    async fn record_step(&mut self) -> Result<()> {
        let model = self.model().map(|m| m.model.clone()).unwrap_or_default();
        let calls: Vec<_> = self
            .step_calls
            .iter()
            .map(|c| {
                let args =
                    serde_json::from_str(&c.args_json).unwrap_or_else(|_| json!(c.args_json));
                json!({ "id": c.id, "name": c.name, "args": args })
            })
            .collect();
        let (think, sign) = self.step_think.clone();
        let mut body = json!({ "step": self.step, "text": self.step_text, "calls": calls });
        if !sign.is_empty() {
            body["thinking"] = json!({ "text": think, "signature": sign, "model": model });
        }
        self.emit_step("step.model", body).await?;
        self.active
            .in_loop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let mut parts = Vec::new();
        if !sign.is_empty() {
            parts.push(Part::Thinking {
                text: think,
                signature: sign,
            });
        }
        if !self.step_text.trim().is_empty() {
            parts.push(Part::Text(self.step_text.clone()));
        }
        for c in &self.step_calls {
            parts.push(Part::ToolUse {
                id: c.id.clone(),
                name: c.name.clone(),
                args_json: c.args_json.clone(),
            });
        }
        self.messages.push(Message {
            role: Role::Assistant,
            content: parts,
        });
        Ok(())
    }

    /// A step is over: its results, what the user interjected and any hints
    /// go to the model as one message; then a stuck check.
    async fn review(&mut self, mut results: Vec<Part>) -> Result<Phase> {
        for said in self.read_interjections().await? {
            results.push(Part::Text(said));
        }
        results.extend(std::mem::take(&mut self.hints).into_iter().map(Part::Text));
        // going round in circles: a reminder first, the stuck card after (#292)
        let stuck = self.tracker.stuck();
        if let Some(said) = self.tracker.nudge() {
            self.emit("loop.hint", json!({ "text": said })).await?;
            results.push(Part::Text(said.to_owned()));
        }
        if !results.is_empty() {
            self.messages.push(Message {
                role: Role::User,
                content: results,
            });
        }
        if let Some(why) = stuck {
            return Ok(Phase::Paused(Pause::Stuck(why)));
        }
        Ok(Phase::Prepare)
    }

    /// Close the turn.
    async fn end(&mut self, end: End) -> Result<()> {
        let Some(m) = self.model().cloned() else {
            return self
                .finish_failed("no_model", &anybot_core::coded("no_model", &[]))
                .await;
        };
        match end {
            End::Done => {
                self.outcome.done = true;
                self.finish("done", &m).await
            }
            End::Stopped => {
                self.outcome.stopped = true;
                self.finish("stopped", &m).await
            }
            End::TimedOut => {
                self.outcome.stopped = true;
                let note = anybot_core::coded("note_nobody_answered", &[]);
                self.emit("turn.note", json!({ "text": note })).await?;
                self.finish("stopped", &m).await
            }
            End::Failed(kind, message) => self.finish_failed(&kind, &message).await,
        }
    }
}
