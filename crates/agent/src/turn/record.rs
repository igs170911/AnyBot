//! The events a turn writes about itself: its steps, notes and its end.

use anybot_core::coded;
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

    pub(super) async fn finish(&self, reason: &str, m: &BotModel) -> Result<()> {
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

    pub(super) async fn finish_failed(&self, error_kind: &str, message: &str) -> Result<()> {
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
