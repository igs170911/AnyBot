//! The events a turn writes about itself: its steps, notes and its end.

use anybot_core::coded;
use anybot_provider::{Message, Part, Role};
use anybot_store::BotModel;
use serde_json::{Value, json};

use super::{Turn, ms};
use crate::error::Result;

impl Turn<'_> {
    pub(super) async fn emit(&self, kind: &str, mut body: Value) -> Result<u64> {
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
    pub(super) async fn emit_step(&self, kind: &str, body: Value) -> Result<u64> {
        let step = Some(self.step);
        self.agent
            .note_at(self.thread, self.id, step, kind, body)
            .await
    }

    /// How a model is called in notes: the model, then its service.
    pub(super) async fn label(&self, m: &BotModel) -> String {
        match self.agent.db().get_provider(m.provider_id).await {
            Ok(Some(p)) => format!("{}・{}", m.model, p.name),
            _ => m.model.clone(),
        }
    }

    /// When the Bot answers with another model than its last answer used
    /// (the user changed it), say so beside the answer. Not in a group chat.
    /// Returns whether the model changed.
    pub(super) async fn note_model_change(&self, first: &BotModel) -> Result<bool> {
        if self.speaker.is_some() {
            return Ok(false);
        }
        let ends = self
            .agent
            .db()
            .thread_events_of_kind(self.thread.id, "turn.ended", 0, u64::MAX)
            .await?;
        let last = ends.iter().rev().find_map(|e| {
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

    /// Compute the deterministic task assessment from this turn's durable events and goal state (INV-rule-3).
    async fn assess_end(&self, reason: &str) -> Result<(anybot_core::TaskAssessment, usize)> {
        let events = self
            .agent
            .db()
            .turn_tool_events(self.thread.id, self.id)
            .await?;
        let runs = super::reply::runs::runs_of(&events);
        let ledger = anybot_core::Ledger::from_runs(&runs);
        let notes = self.agent.work_notes(self.thread.id).await?;
        let goal = notes.as_deref().and_then(crate::goal::notes::goal);
        let (has_goal, goal_verified) = match goal {
            Some(g) => (true, g.verified),
            None => (false, false),
        };
        let assessment = anybot_core::assess_turn(reason, &ledger, has_goal, goal_verified);
        Ok((assessment, ledger.open.len()))
    }

    /// Drop this thread's temporary screenshots when `files.temp_keep_hours` is `0`.
    async fn sweep_temp_shots(&self) {
        let db = self.agent.db();
        if anybot_store::should_drop_on_turn_end(db.temp_keep_hours().await)
            && let Err(e) = db.sweep_thread_temp_files(self.thread.id).await
        {
            eprintln!("cleaning turn screenshots failed: {e}");
        }
    }

    pub(super) async fn finish(&mut self, reason: &str, m: &BotModel) -> Result<()> {
        self.settle().await?;
        let stopped = reason == "stopped";
        if !stopped || !self.text.is_empty() {
            let mut body = json!({
                "text": self.text,
                "final": self.step_text,
                "interrupted": stopped,
            });
            self.keep_original(&mut body);
            self.emit("text.done", body).await?;
        }
        let (assessment, open_effects) = self.assess_end(reason).await?;
        let body = json!({
            "reason": reason,
            "assessment": assessment.as_str(),
            "open_effects": open_effects,
            "usage": self.total,
            "steps": self.step,
            "duration_ms": ms(self.started),
            "provider_id": m.provider_id,
            "model": m.model,
        });
        self.sweep_temp_shots().await;
        self.emit("turn.ended", body).await?;
        Ok(())
    }

    pub(super) async fn finish_failed(&mut self, error_kind: &str, message: &str) -> Result<()> {
        self.settle().await?;
        if !self.text.is_empty() {
            let mut body =
                json!({ "text": self.text, "final": self.step_text, "interrupted": true });
            self.keep_original(&mut body);
            self.emit("text.done", body).await?;
        }
        let (assessment, open_effects) = self.assess_end("failed").await?;
        let body = json!({
            "reason": "failed",
            "assessment": assessment.as_str(),
            "open_effects": open_effects,
            "error_kind": error_kind,
            "message": message,
            "usage": self.total,
            "steps": self.step,
            "duration_ms": ms(self.started),
        });
        self.sweep_temp_shots().await;
        self.emit("turn.ended", body).await?;
        Ok(())
    }

    /// Write what the model said in a step that asked for tools, and add it
    /// to the conversation the next step sends.
    pub(super) async fn record_step(&mut self) -> Result<()> {
        self.release_reply().await?;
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
}
