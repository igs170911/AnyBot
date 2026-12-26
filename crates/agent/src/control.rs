//! What the user does about a turn that has paused or stopped: continue an
//! interrupted one, and look after the length of the conversation
//! (FR-loop-13, 18).

use anybot_provider::Tool;
use anybot_store::{BotModel, NewEvent, Thread};
use serde::Serialize;
use serde_json::{Value, json};

use crate::agent::{Agent, lock};
use crate::error::{Error, Result};
use crate::looping::{
    Estimator, LoopSettings, Style, Writer, boundary_when, percent, recent_user, render, summarize,
};
use crate::meter::Meter;
use crate::projection::{Item, Status};
use crate::prompt::{Files, Replay, build_messages_with};
use crate::turn::collapse_end;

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
    /// Where the conversation really is too long for the model, in percent.
    pub full_pct: u32,
    /// An external agent said the numbers: it keeps the conversation and
    /// tidies it itself, so summarising here does not make it shorter.
    pub own: bool,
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

    /// The conversation's length now, for the bar above the chat: what the next turn will find.
    pub async fn context_info(&self, thread_id: i64) -> Result<ContextInfo> {
        let thread = self.thread(thread_id).await?;
        let who = self.speaker_of(&thread).await?;
        // what the next turn reads: not what the newest summary replaced
        let events = self.prompt_recent(&thread).await?;
        self.length_of(&thread, who, &events).await
    }

    async fn length_of(
        &self,
        thread: &Thread,
        who: i64,
        events: &[anybot_store::Event],
    ) -> Result<ContextInfo> {
        let model = self.first_model(who).await?;
        let name = model.as_ref().map(|m| m.model.as_str());
        let set = LoopSettings::load(self.db(), self.tuning(), who)
            .await
            .for_model(name);
        let summarized = events.iter().any(|e| e.data.kind == "context.summary");
        if let Some((tokens, window)) = model.as_ref().and_then(|m| said_by_agent(events, m)) {
            return Ok(ContextInfo {
                tokens,
                window,
                percent: percent(tokens, window),
                start_pct: set.full_pct,
                stop_pct: set.full_pct,
                full_pct: set.full_pct,
                own: true,
                summarized,
            });
        }
        let messages = self.plain_messages(thread, events, name).await?;
        let defs = self.tool_defs_of(who).await;
        let mut est = Estimator::default();
        est.recall(events, model.as_ref());
        let tokens = est.estimate(&messages, &defs);
        Ok(ContextInfo {
            tokens,
            window: set.window,
            percent: percent(tokens, set.window),
            start_pct: set.start_pct,
            stop_pct: set.stop_pct,
            full_pct: set.full_pct,
            own: false,
            summarized,
        })
    }

    /// The model the next turn begins with: the first one that is not resting after a failure.
    async fn first_model(&self, who: i64) -> Result<Option<BotModel>> {
        let models = self.db().get_bot_models(who).await?;
        Ok(self.ready_models(models).into_iter().next())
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
        let first = self.first_model(who).await?;
        let set = LoopSettings::load(self.db(), self.tuning(), who)
            .await
            .for_model(first.as_ref().map(|m| m.model.as_str()));
        let events = self.prompt_history(&thread).await?;
        let full = self.length_of(&thread, who, &events).await?.percent >= set.start_pct;
        let Some(boundary) = boundary_when(&events, set.keep, full) else {
            return Err(Error::invalid("nothing_to_summarize"));
        };
        let Some(m) = first else {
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
        let gateway = self.inner.gateway.clone();
        let meter = Meter::new(self.db().clone(), gateway, "summary", Some(thread.bot_id));
        let by = Writer {
            provider_id: m.provider_id,
            model: &m.model,
            style: Style::of(thread.project_dir.is_some(), set.window),
        };
        let (got, usage) = summarize(&meter, by, text).await;
        let text = match got {
            Ok(t) if !t.trim().is_empty() => t,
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
        self.note_context(&thread, "context.summary", &body).await?;
        // long results among the messages that stay may still fill it: they go too
        let events = self.prompt_history(&thread).await?;
        if self.length_of(&thread, who, &events).await?.percent >= set.start_pct
            && let Some(end) = collapse_end(&events)
        {
            let body = json!({ "before_seq": end });
            self.note_context(&thread, "context.collapsed", &body)
                .await?;
        }
        Ok(())
    }

    async fn note_context(&self, thread: &Thread, kind: &str, body: &Value) -> Result<()> {
        let mut e = NewEvent::new(kind, "user", body.to_string());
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

/// How long the conversation of `model`'s agent is, and what it reads at most,
/// as the agent said in its latest call that told.
fn said_by_agent(events: &[anybot_store::Event], model: &BotModel) -> Option<(u64, u64)> {
    let calls = events.iter().rev().filter(|e| e.data.kind == "model.call");
    calls
        .filter_map(|e| serde_json::from_str::<Value>(&e.data.body).ok())
        .filter(|b| b["provider_id"] == model.provider_id && b["model"] == model.model)
        .find_map(|b| Some((b["context_used"].as_u64()?, b["context_window"].as_u64()?)))
}
