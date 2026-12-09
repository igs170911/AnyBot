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

/// How many times an answer cut at the output limit is continued.
const MAX_CONTINUE: u32 = 3;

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
        self.forced = self.mentions().await?;
        self.start_approved().await?;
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
        self.replies.begin_step();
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
        crate::prompt_blobs::offload(self.agent.db(), &mut body["messages"]).await;
        self.emit_step("step.prompt", body).await?;
        Ok(Phase::Model)
    }

    /// The model answers; either that is the end, or tools were asked for.
    async fn model_step(&mut self) -> Result<Phase> {
        // a Bot the user @-named is asked first, whatever the model would do
        if !self.forced.is_empty() {
            self.step_calls = std::mem::take(&mut self.forced);
            self.cut.0 = false;
            self.record_step().await?;
            return Ok(Phase::Tools(self.step_calls.clone()));
        }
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
            ModelEnd::Finished if self.step_calls.is_empty() => self.answered().await?,
            ModelEnd::Finished => {
                self.cut.0 = false;
                self.record_step().await?;
                Phase::Tools(self.step_calls.clone())
            }
        })
    }

    /// The model answered without asking for tools: the end, unless the
    /// answer was cut at the output limit (it goes on, a few times at most)
    /// or the user sent a message meanwhile (it is answered in this turn).
    async fn answered(&mut self) -> Result<Phase> {
        // the rules look at the answer: it may be sent back or asked about first
        if let Some(next) = self.check_reply().await? {
            return Ok(next);
        }
        if self.cut.0 && self.cut.1 < MAX_CONTINUE {
            self.cut.1 += 1;
            self.record_step().await?;
            let said = crate::words::GO_ON_AFTER_CUT;
            self.emit("loop.hint", json!({ "text": said })).await?;
            self.messages.push(Message::text(Role::User, said));
            return Ok(Phase::Prepare);
        }
        // a message the user sent meanwhile, or a background command that
        // ended, is answered in this turn (#292)
        if self
            .active
            .in_loop
            .load(std::sync::atomic::Ordering::Relaxed)
            && (self.interjection_waits().await? || self.job_ended_waits().await?)
        {
            self.cut.0 = false;
            self.record_step().await?;
            return Ok(Phase::Review(Vec::new()));
        }
        // work left by its own account: it goes on (#561)
        if self
            .active
            .in_loop
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            return self.go_on_or_end().await;
        }
        Ok(Phase::End(End::Done))
    }

    /// Work left by its own account goes on (#561), a few times at most; a goal set with /goal goes on until it
    /// is reached: only a model that keeps stopping without doing anything is taken to the person.
    async fn go_on_or_end(&mut self) -> Result<Phase> {
        // a plan is the answer itself: it waits for the person, it does not go on
        if self.mode == crate::goal::mode::Mode::Plan {
            return Ok(Phase::End(End::Done));
        }
        let notes = self.agent.work_notes(self.thread.id).await?;
        let goal = super::go_on::open_goal(notes.as_deref());
        let said = match &goal {
            Some(g) => {
                let ran = self.replies.ran();
                let (at, idle) = self.goal_idle;
                let idle = if at == ran { idle + 1 } else { 1 };
                self.goal_idle = (ran, idle);
                if idle > super::go_on::GOAL_IDLE {
                    self.goal_idle = (ran, 0);
                    self.record_step().await?;
                    return Ok(Phase::Paused(Pause::Stuck("stuck_goal_idle")));
                }
                crate::words::go_on_goal(g)
            }
            None if self.go_on < super::go_on::MAX_GO_ON => {
                match super::go_on::unfinished(notes.as_deref(), &self.step_text) {
                    Some(said) => said,
                    None => return Ok(Phase::End(End::Done)),
                }
            }
            None => return Ok(Phase::End(End::Done)),
        };
        self.go_on += 1;
        self.cut.0 = false;
        self.record_step().await?;
        self.emit("loop.hint", json!({ "text": said })).await?;
        self.messages.push(Message::text(Role::User, said));
        Ok(Phase::Prepare)
    }

    /// A step is over: its results, what the user interjected and any hints
    /// go to the model as one message; then a stuck check.
    async fn review(&mut self, mut results: Vec<Part>) -> Result<Phase> {
        for said in self.read_interjections().await? {
            results.push(Part::Text(said));
        }
        results.extend(std::mem::take(&mut self.hints).into_iter().map(Part::Text));
        // going round in circles: a reminder first, the stuck card after (#292)
        // stuck: change the way first, ask the person only when that does not help (#564)
        let stuck = match self.tracker.verdict() {
            Some(crate::looping::Stuck::Change(_)) => {
                let said = crate::words::STUCK_CHANGE;
                self.emit("loop.hint", json!({ "text": said })).await?;
                results.push(Part::Text(said.to_owned()));
                None
            }
            Some(crate::looping::Stuck::Ask(why)) => Some(why),
            None => None,
        };
        if let Some(said) = self.tracker.nudge() {
            self.emit("loop.hint", json!({ "text": said })).await?;
            results.push(Part::Text(said.to_owned()));
        }
        // background commands that ended meanwhile (#292)
        if let Some(n) = self.agent.job_notice(self.thread.id).await? {
            let body = json!({ "text": n.text, "jobs": n.seqs });
            self.emit("loop.hint", body).await?;
            results.push(Part::Text(n.text));
        }
        if !results.is_empty() {
            self.messages.push(Message {
                role: Role::User,
                content: results,
            });
            // only the newest pictures stay in what the model reads (#555)
            crate::prompt::shots::prune(&mut self.messages);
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
