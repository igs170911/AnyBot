//! Keeping the conversation within what the model can read (FR-loop-11,
//! 13～15): collapse old tool results, summarise in the background, and wait
//! only when there is no other way.

use anybot_provider::{ErrorKind, Message, ProviderError, Usage};
use anybot_store::{BotModel, Event};
use serde_json::{Value, json};
use tokio::sync::oneshot::{self, error::TryRecvError};

mod put_away;

use super::Turn;
use super::machine::{End, TOO_LONG};
use crate::agent::lock;
use crate::error::Result;
use crate::looping::{
    Style, Unwritten, boundary_seq, boundary_when, percent, recent_user, render, summarize,
};
use crate::meter::Meter;
use crate::prompt::Files;

/// A summary the background task wrote.
pub(crate) struct Written {
    /// The text, or why it could not be written.
    pub result: std::result::Result<String, Unwritten>,
    /// What writing it used, either way.
    pub usage: Usage,
    /// Everything before this seq is covered by it.
    pub boundary: u64,
    /// The user's latest sayings before it, kept as written.
    pub recent: Vec<String>,
}

/// A summary on its way from the background task.
pub(crate) type Coming = oneshot::Receiver<Written>;

/// What waiting for a summary came to.
enum Waited {
    Applied,
    Nothing,
    Stopped,
}

impl Turn<'_> {
    /// How full the conversation is, in percent of what the model reads.
    pub(super) fn fullness(&self) -> u32 {
        percent(self.tokens(), self.set.window)
    }

    fn tokens(&self) -> u64 {
        self.est.estimate(&self.messages, &self.tool_defs())
    }

    /// Before a step: take a finished summary, collapse old results when
    /// the conversation is half full, start a summary if that is not
    /// enough, and wait for it only at the hard limit.
    pub(super) async fn manage_context(&mut self) -> Result<Option<End>> {
        self.apply_ready().await?;
        let mut pct = self.fullness();
        if pct < self.set.start_pct {
            return Ok(None);
        }
        // Collapsing rewrites the history and with it the provider's prompt
        // cache, so it is done in batches: only when enough would go at once
        // (or at the hard limit). The summary starts as if it had been done.
        let (after, savings) = self.collapse_plan().await?;
        let batch = self.set.window * u64::from(self.set.collapse_batch_pct) / 100;
        let mut eff = after;
        if (pct >= self.set.stop_pct || savings >= batch) && self.collapse_old().await? {
            pct = self.fullness();
            eff = pct;
        }
        // a turn that had none yet needs no rest: in a chat of short turns no turn would ever get that far
        let rest = u32::try_from(self.set.keep.max(3)).unwrap_or(3);
        let rested = self.summarized_at.is_none_or(|at| self.step >= at + rest);
        if eff >= self.set.start_pct && self.summary.is_none() && rested {
            self.start_summary().await?;
        }
        if pct >= self.set.stop_pct {
            // one that just failed is not asked for again at every step the model can read anyway
            let wait = self.summary.is_some() || rested || !self.est.was_read(self.tokens());
            if wait && self.wait_summary().await? == Waited::Stopped {
                return Ok(Some(End::Stopped));
            }
            // the newest results may be what made it too long (#293)
            if self.fullness() >= self.set.full_pct && self.collapse_all().await? {
                self.say("note_too_long_collapse").await?;
            }
            // the window is what the model is thought to read: what it has read before still goes
            // to it, and it says itself when that is too long (`too_long`)
            let full = |t: &Self| t.fullness() >= t.set.full_pct && !t.est.was_read(t.tokens());
            if full(self) && !(self.put_away_older(None).await? && !full(self)) {
                let kind = ErrorKind::ContextTooLong.name().to_owned();
                return Ok(Some(End::Failed(kind, anybot_core::coded(TOO_LONG, &[]))));
            }
        }
        Ok(None)
    }

    /// What the conversation would come to if the old results were collapsed
    /// now: its fullness in percent, and the tokens that would go. Nothing is
    /// written; the log gets a made-up `context.collapsed` for the estimate.
    async fn collapse_plan(&self) -> Result<(u32, u64)> {
        let mut events = self.agent.prompt_recent(self.thread).await?;
        let Some(boundary) = collapse_boundary(&events, self.set.keep) else {
            return Ok((self.fullness(), 0));
        };
        let at = events.last().map_or(0, |e| e.seq) + 1;
        let body = json!({ "before_seq": boundary }).to_string();
        let data = anybot_store::NewEvent::new("context.collapsed", "bot", body);
        events.push(Event {
            seq: at,
            at_ms: 0,
            data,
        });
        let files = self.agent.load_files(&events).await?;
        let mut messages = self.build_from(&events, &files);
        crate::prompt::add_viewed_note(&mut messages, &events);
        let defs = self.tool_defs();
        let now = self.est.estimate(&self.messages, &defs);
        let then = self.est.estimate(&messages, &defs);
        Ok((percent(then, self.set.window), now.saturating_sub(then)))
    }

    /// Tool results older than the last messages become a one-line note
    /// (no model call). `false` if there was nothing to collapse.
    pub(super) async fn collapse_old(&mut self) -> Result<bool> {
        let events = self.agent.prompt_recent(self.thread).await?;
        let Some(boundary) = collapse_boundary(&events, self.set.keep) else {
            return Ok(false);
        };
        self.emit("context.collapsed", json!({ "before_seq": boundary }))
            .await?;
        self.reload().await?;
        Ok(true)
    }

    /// Every long tool result becomes a one-line note, the newest too: the
    /// last way to fit before giving up (they stay readable with
    /// `read_result`). `false` if there was none.
    async fn collapse_all(&mut self) -> Result<bool> {
        let events = self.agent.prompt_recent(self.thread).await?;
        let Some(end) = collapse_end(&events) else {
            return Ok(false);
        };
        self.emit("context.collapsed", json!({ "before_seq": end }))
            .await?;
        self.reload().await?;
        Ok(true)
    }

    /// Begin writing a summary of everything before the last messages, in
    /// the background. The loop goes on meanwhile.
    pub(super) async fn start_summary(&mut self) -> Result<()> {
        let events = self.agent.prompt_recent(self.thread).await?;
        let full = self.fullness() >= self.set.stop_pct;
        let Some(boundary) = boundary_when(&events, self.set.keep, full) else {
            return Ok(());
        };
        let before: Vec<Event> = events
            .iter()
            .filter(|e| e.seq < boundary)
            .cloned()
            .collect();
        let text = render(&self.build_from(&before, &Files::new()));
        // the model in use first, then the Bot's others
        let (used, rest) = self.models.split_at(self.cur.min(self.models.len()));
        let models: Vec<BotModel> = rest.iter().chain(used).cloned().collect();
        if models.is_empty() {
            return Ok(());
        }
        let recent = recent_user(
            &events,
            boundary,
            crate::looping::RECENT_SAYINGS,
            &self.zone,
        );
        let style = Style::of(!self.project.is_empty(), self.set.window);
        let meter = self.meter("summary");
        let curator = self.agent.inner.curator.clone();
        let thread = self.thread.id;
        let (tx, rx) = oneshot::channel();
        tokio::spawn(async move {
            // what was said is taken into memory before the summary can swallow it (FR-mem-26)
            curator.before_summary(thread).await;
            let (result, usage) = summarize(&meter, &models, style, &text).await;
            let _ = tx.send(Written {
                result,
                usage,
                boundary,
                recent,
            });
        });
        self.summary = Some(rx);
        Ok(())
    }

    /// Add auxiliary model usage (e.g. background summary) into the turn total
    /// without distorting the main-loop context [`Estimator`] (`INV-ctx-4`).
    pub(super) fn add_aux_usage(&mut self, u: Usage) {
        crate::meter::add(&mut self.total, u);
    }

    /// Asks models beside this turn's steps, counted for its task.
    pub(super) fn meter(&self, purpose: &'static str) -> Meter {
        let (db, gateway) = (self.agent.db().clone(), self.agent.inner.gateway.clone());
        Meter::new(db, gateway, purpose, Some(self.thread.bot_id)).in_turn(
            self.thread.id,
            self.id,
            self.step,
        )
    }

    /// Live state preserved across a summary: work notes, running background
    /// commands, plus any still-unverified edits of this turn (`INV-ctx-4`).
    async fn turn_live_state(&self) -> Result<Option<String>> {
        let mut parts = Vec::new();
        if let Some(base) = self.agent.live_state(self.thread.id).await? {
            parts.push(base);
        }
        let events = self
            .agent
            .db()
            .turn_tool_events(self.thread.id, self.id)
            .await?;
        let runs = super::reply::runs::runs_of(&events);
        let mut targets = Vec::new();
        for ch in anybot_core::open_changes(&runs) {
            if !ch.target.is_empty() && !targets.contains(&ch.target) {
                targets.push(ch.target);
            }
        }
        if !targets.is_empty() {
            parts.push(crate::words::open_changes_note(&targets));
        }
        Ok((!parts.is_empty()).then(|| parts.join("\n\n")))
    }

    /// Put a finished summary in place of what it covers.
    async fn apply(&mut self, w: Written) -> Result<bool> {
        self.summarized_at = Some(self.step);
        self.add_aux_usage(w.usage);
        match w.result {
            Ok(text) => {
                let mut body = json!({
                    "text": text,
                    "keep_from_seq": w.boundary,
                    "recent_user": w.recent,
                    "state": self.turn_live_state().await?,
                });
                if w.usage != Usage::default() {
                    body["usage"] = json!(w.usage);
                }
                self.emit("context.summary", body).await?;
                self.reload().await?;
                Ok(true)
            }
            Err(e) => {
                if self.fullness() >= self.set.stop_pct
                    && self.failed_often().await?
                    && self.put_away_older(e.short.as_deref()).await?
                {
                    return Ok(true);
                }
                let note = anybot_core::coded("note_summary_failed", &[]);
                self.emit("turn.note", json!({ "text": note })).await?;
                Ok(false)
            }
        }
    }

    /// The turn is over: a summary still being written is for the next turn of the conversation.
    pub(super) fn leave_summary(&mut self) {
        if let Some(rx) = self.summary.take() {
            lock(&self.agent.inner.summaries).insert(self.thread.id, rx);
        }
    }

    /// Take the summary if the background task is done; never waits.
    async fn apply_ready(&mut self) -> Result<()> {
        let Some(rx) = self.summary.as_mut() else {
            return Ok(());
        };
        match rx.try_recv() {
            Ok(w) => {
                self.summary = None;
                self.apply(w).await?;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Closed) => self.summary = None,
        }
        Ok(())
    }

    /// Wait for the summary (starting one if none is running).
    async fn wait_summary(&mut self) -> Result<Waited> {
        if self.summary.is_none() {
            self.start_summary().await?;
        }
        let Some(rx) = self.summary.take() else {
            return Ok(Waited::Nothing);
        };
        let mut stop = self.stop.clone();
        let got = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => return Ok(Waited::Stopped),
            r = rx => r,
        };
        let Ok(w) = got else {
            return Ok(Waited::Nothing);
        };
        Ok(if self.apply(w).await? {
            Waited::Applied
        } else {
            Waited::Nothing
        })
    }

    /// The provider says the conversation is too long (or the model is slow
    /// to begin on a long one): take away pictures, then collapse old
    /// results, then summarise, each once, and ask again (FR-loop-14).
    /// `true` if something was done and the call should be tried again.
    pub(super) async fn too_long(&mut self, e: &ProviderError) -> Result<bool> {
        let slow = e.kind == ErrorKind::Temporary
            && !self.output_started
            && self.fullness() >= self.set.start_pct;
        if e.kind != ErrorKind::ContextTooLong && !slow {
            return Ok(false);
        }
        if !self.rescue.images {
            self.rescue.images = true;
            if !self.strip && self.messages.iter().any(Message::has_image) {
                self.strip = true;
                return self.say("note_too_long_images").await;
            }
        }
        if !self.rescue.collapse {
            self.rescue.collapse = true;
            if self.collapse_old().await? {
                return self.say("note_too_long_collapse").await;
            }
        }
        if !self.rescue.summary {
            self.rescue.summary = true;
            if self.wait_summary().await? == Waited::Applied {
                return self.say("note_too_long_summary").await;
            }
            // a service that is only slow or away says nothing about the summary
            if e.kind == ErrorKind::ContextTooLong && self.put_away_older(None).await? {
                return Ok(true);
            }
        }
        if !self.rescue.all {
            self.rescue.all = true;
            if self.collapse_all().await? {
                return self.say("note_too_long_collapse").await;
            }
        }
        Ok(false)
    }

    async fn say(&self, code: &str) -> Result<bool> {
        let note = anybot_core::coded(code, &[]);
        self.emit("turn.note", json!({ "text": note })).await?;
        Ok(true)
    }
}

impl PartialEq for Waited {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// Whether a `tool.finished` event holds a result worth collapsing.
fn long_result(e: &Event) -> bool {
    serde_json::from_str::<Value>(&e.data.body)
        .ok()
        .and_then(|b| Some(b.get("text")?.as_str()?.chars().count() > 200))
        .unwrap_or(false)
}

/// Where to collapse up to for every long tool result to go, the newest too; `None` if none is left.
pub(crate) fn collapse_end(events: &[Event]) -> Option<u64> {
    let done = crate::prompt::collapsed_before(events);
    events
        .iter()
        .any(|e| e.data.kind == "tool.finished" && e.seq >= done && long_result(e))
        .then(|| events.last().map(|e| e.seq + 1))?
}

/// Where old long tool results would be collapsed up to; `None` if there is
/// no such result before the last `keep` messages.
fn collapse_boundary(events: &[Event], keep: usize) -> Option<u64> {
    let boundary = boundary_seq(events, keep)?;
    let done = crate::prompt::collapsed_before(events);
    events
        .iter()
        .any(|e| {
            e.data.kind == "tool.finished" && e.seq < boundary && e.seq >= done && long_result(e)
        })
        .then_some(boundary)
}
