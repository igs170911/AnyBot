//! What the user does about a turn that has paused or stopped: continue an
//! interrupted one, and look after the length of the conversation
//! (FR-loop-13, 18).

use anybot_provider::Tool;
use anybot_store::{NewEvent, Thread};
use serde::Serialize;
use serde_json::{Value, json};

use crate::agent::{Agent, lock};
use crate::error::{Error, Result};
use crate::looping::{
    Estimator, LoopSettings, boundary_seq, percent, recent_user, render, summarize_with_usage,
};
use crate::projection::{Item, Status};
use crate::prompt::{Files, Replay, build_messages_with};

mod auto_resume;
#[cfg(test)]
mod tests;

pub use auto_resume::RESUME_WITHIN_MS;

/// How full the conversation is: the 「對話長度」 bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContextInfo {
    /// Estimated tokens the next request would carry.
    pub tokens: u64,
    /// What the model reads at most.
    pub window: u64,
    /// `tokens` as a percent of `window`.
    pub percent: u32,
    /// Where the background summary starts, in percent.
    pub start_pct: u32,
    /// Where the loop waits for a summary, in percent.
    pub stop_pct: u32,
    /// Whether part of the conversation is already a summary.
    pub summarized: bool,
}

impl Agent {
    /// Go on with the last turn, which a restart interrupted. The tools that
    /// finished are not run again; the model is told which may have run.
    pub async fn resume(&self, thread_id: i64) -> Result<()> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if self.active(thread_id).is_some() {
            return Err(Error::Busy);
        }
        self.recover(&thread).await?;
        match self
            .newest_item(thread_id, |i| {
                !matches!(i, Item::Notice { .. } | Item::Margin { .. })
            })
            .await?
        {
            Some(Item::Bot {
                status: Status::Interrupted,
                ..
            }) => {
                self.start_with(&thread, None);
                Ok(())
            }
            _ => Err(Error::invalid("turn_not_interrupted")),
        }
    }

    /// The conversation's length now, for the bar above the chat.
    pub async fn context_info(&self, thread_id: i64) -> Result<ContextInfo> {
        let thread = self.thread(thread_id).await?;
        let who = self.speaker_of(&thread).await?;
        let model = self.db().get_bot_models(who).await?.into_iter().next();
        let set = LoopSettings::load(self.db(), self.tuning(), who)
            .await
            .for_model(model.as_ref().map(|m| m.model.as_str()));
        let events = self.prompt_history(&thread).await?;
        let messages = self
            .plain_messages(&thread, &events, model.as_ref().map(|m| m.model.as_str()))
            .await?;
        let defs = self.tool_defs_of(who).await;
        let est = Estimator::with_factor(learned_factor(&events));
        let tokens = est.estimate(&messages, &defs);
        Ok(ContextInfo {
            tokens,
            window: set.window,
            percent: percent(tokens, set.window),
            start_pct: set.start_pct,
            stop_pct: set.stop_pct,
            summarized: events.iter().any(|e| e.data.kind == "context.summary"),
        })
    }

    /// 「整理對話」: summarise everything but the last messages now.
    /// Only while the thread is idle.
    pub async fn summarize_now(&self, thread_id: i64) -> Result<()> {
        let thread = self.thread(thread_id).await?;
        if self.active(thread_id).is_some() {
            return Err(Error::Busy);
        }
        // one the last turn left in the writing covers less than this one will
        lock(&self.inner.summaries).remove(&thread_id);
        let who = self.speaker_of(&thread).await?;
        let set = LoopSettings::load(self.db(), self.tuning(), who).await;
        let events = self.prompt_history(&thread).await?;
        let Some(boundary) = boundary_seq(&events, set.keep) else {
            return Err(Error::invalid("nothing_to_summarize"));
        };
        let Some(m) = self.db().get_bot_models(who).await?.into_iter().next() else {
            return Err(Error::invalid("no_model"));
        };
        let before: Vec<_> = events
            .iter()
            .filter(|e| e.seq < boundary)
            .cloned()
            .collect();
        let text = render(
            &self
                .plain_messages(&thread, &before, Some(&m.model))
                .await?,
        );
        self.inner.curator.before_summary(thread.id).await;
        let got =
            summarize_with_usage(self.inner.gateway.clone(), m.provider_id, m.model, text).await;
        let (text, usage) = match got {
            Ok((t, u)) if !t.trim().is_empty() => (t, u),
            Ok(_) => return Err(Error::invalid("summary_empty")),
            Err(e) => {
                return Err(Error::invalid_with(
                    "summarize_failed",
                    &[("why", &e.message)],
                ));
            }
        };
        let mut body = json!({
            "text": text,
            "keep_from_seq": boundary,
            "recent_user": recent_user(
                &events,
                boundary,
                crate::looping::RECENT_SAYINGS,
                &anybot_tools::zone(self.db()).await,
            ),
            "manual": true,
            "state": self.live_state(thread.id).await?,
        });
        if usage != anybot_provider::Usage::default() {
            body["usage"] = json!(usage);
        }
        let mut e = NewEvent::new("context.summary", "user", body.to_string());
        e.bot_id = Some(thread.bot_id);
        e.thread_id = Some(thread.id);
        self.db().append(e).await?;
        Ok(())
    }

    /// The whole prompt a step sent to the model (FR-loop-3), as the activity
    /// log stored it: a prompt that only grew was written as what was added to
    /// an earlier one (of the same turn or the turn before), so those are read
    /// to put it back together. One whose base the upkeep removed reads as expired.
    pub async fn step_prompt(&self, thread_id: i64, turn: i64, step: u32) -> Result<Vec<Value>> {
        let rows: Vec<anybot_store::PromptRow> = self
            .db()
            .thread_events_of_kind(thread_id, "step.prompt", 0, u64::MAX)
            .await?
            .into_iter()
            .map(|e| anybot_store::PromptRow {
                seq: i64::try_from(e.seq).unwrap_or(i64::MAX),
                turn: e.data.turn_id,
                step: e.data.step,
                body: e.data.body,
            })
            .collect();
        let at = rows
            .iter()
            .rposition(|r| r.turn == Some(turn) && r.step.is_some_and(|s| s <= i64::from(step)))
            .ok_or(Error::NotFound)?;
        let messages = anybot_store::rebuild_prompt(&rows, at).unwrap_or_default();
        Ok(crate::prompt_blobs::resolve(self.db(), messages).await)
    }

    /// The Bot whose settings and models a thread uses (a group chat uses its first member's).
    async fn speaker_of(&self, thread: &Thread) -> Result<i64> {
        let db = self.db();
        match db.get_bot(thread.bot_id).await? {
            Some(b) if b.kind == "group" => Ok(db
                .group_members(b.id)
                .await?
                .first()
                .copied()
                .unwrap_or(b.id)),
            _ => Ok(thread.bot_id),
        }
    }

    /// The messages of `events` with no pictures loaded (for measuring and summarising).
    async fn plain_messages(
        &self,
        thread: &Thread,
        events: &[anybot_store::Event],
        model: Option<&str>,
    ) -> Result<Vec<anybot_provider::Message>> {
        let instructions = match self.db().get_bot(thread.bot_id).await? {
            Some(b) if b.kind != "group" => b.instructions,
            _ => String::new(),
        };
        let replay = Replay {
            model,
            ..Replay::default()
        };
        Ok(build_messages_with(
            &instructions,
            events,
            &Files::new(),
            replay,
        ))
    }

    async fn tool_defs_of(&self, who: i64) -> Vec<Tool> {
        self.toolbox()
            .offered(self.db(), who)
            .await
            .iter()
            .map(|t| Tool {
                name: t.name().to_owned(),
                description: t.description().to_owned(),
                parameters: t.schema(),
            })
            .collect()
    }
}

/// How the service counted against the guess in the latest call. The guess is of the whole
/// prompt, so the count is too: most of a long conversation is read from the prompt cache.
fn learned_factor(events: &[anybot_store::Event]) -> f64 {
    events
        .iter()
        .rev()
        .filter(|e| e.data.kind == "model.call")
        .find_map(|e| {
            let b: Value = serde_json::from_str(&e.data.body).ok()?;
            let num = |k: &str| b.get(k).and_then(Value::as_u64).unwrap_or(0);
            let input = num("input") + num("cache_read") + num("cache_write");
            let est = num("est_input");
            (input > 0 && est > 0).then(|| input as f64 / est as f64)
        })
        .unwrap_or(1.0)
}
