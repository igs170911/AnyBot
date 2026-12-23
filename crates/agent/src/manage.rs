//! Managing threads: list, create, rename, archive, delete, fork, read marks, search.

use anybot_store::{Event, NewEvent, SearchHit, Thread, TitleHit};
use serde::Serialize;
use serde_json::json;

use crate::agent::{Agent, lock};
use crate::error::{Error, Result};
use crate::projection::{Item, Status, project};
use crate::slots::ThreadState;

/// Longest emoji accepted, in characters (a family emoji is several).
const MAX_EMOJI_CHARS: usize = 16;

/// A thread in a Bot's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadSummary {
    /// The thread.
    pub thread: Thread,
    /// What it is doing now.
    pub state: ThreadState,
    /// Whether it has a reply the device has not seen.
    pub unread: bool,
    /// Whether its last task did not get done, and the device has not looked since.
    pub failed: bool,
}

/// Where a forked thread comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct ForkInfo {
    /// The source thread.
    pub thread_id: i64,
    /// Its title.
    pub title: String,
    /// The last message copied.
    pub seq: u64,
}

impl Agent {
    /// A new thread for the Bot.
    pub async fn create_thread(&self, bot_id: i64) -> Result<Thread> {
        self.db()
            .create_thread(bot_id)
            .await?
            .ok_or(Error::NotFound)
    }

    /// One page of the Bot's threads, most recent first; `before` is the
    /// `(updated_ms, id)` of the last row of the page before.
    pub async fn list_threads(
        &self,
        bot_id: i64,
        archived: bool,
        before: Option<(i64, i64)>,
        limit: u32,
        device: &str,
    ) -> Result<Vec<ThreadSummary>> {
        self.list_threads_in(bot_id, archived, None, before, limit, device)
            .await
    }

    /// [`Agent::list_threads`], also keeping apart the threads a scheduled
    /// workflow started (`scheduled`: only them, none of them, or both).
    pub async fn list_threads_in(
        &self,
        bot_id: i64,
        archived: bool,
        scheduled: Option<bool>,
        before: Option<(i64, i64)>,
        limit: u32,
        device: &str,
    ) -> Result<Vec<ThreadSummary>> {
        let rows = self
            .db()
            .list_threads_in(bot_id, archived, scheduled, before, limit, device)
            .await?;
        let waiting = self.db().threads_waiting(bot_id).await?;
        Ok(rows
            .into_iter()
            .map(|r| ThreadSummary {
                state: if waiting.contains(&r.thread.id) {
                    ThreadState::Waiting
                } else {
                    self.state_of(r.thread.id)
                },
                thread: r.thread,
                unread: r.unread,
                failed: r.failed,
            })
            .collect())
    }

    /// Give the thread a title; an empty one goes back to the automatic title.
    pub async fn rename_thread(&self, thread_id: i64, title: &str) -> Result<Thread> {
        match self.db().rename_thread(thread_id, title).await {
            Err(anybot_store::Error::BadTitle) => Err(Error::invalid("bad_title")),
            other => other?.ok_or(Error::NotFound),
        }
    }

    /// Archive or restore a thread. A thread that is running or waiting
    /// cannot be archived.
    pub async fn set_archived(&self, thread_id: i64, archived: bool) -> Result<Thread> {
        self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        if archived && self.state_of(thread_id) != ThreadState::Idle {
            return Err(Error::Busy);
        }
        self.db()
            .set_archived(thread_id, archived)
            .await?
            .ok_or(Error::NotFound)
    }

    /// Delete a thread (its events stay); a running one is stopped first.
    pub async fn delete_thread(&self, thread_id: i64) -> Result<()> {
        self.thread(thread_id).await?;
        self.stop(thread_id);
        lock(&self.inner.summaries).remove(&thread_id);
        if self.db().delete_thread(thread_id).await? {
            Ok(())
        } else {
            Err(Error::NotFound)
        }
    }

    /// Take the deletion of a thread back.
    pub async fn undelete_thread(&self, thread_id: i64) -> Result<Thread> {
        self.db()
            .undelete_thread(thread_id)
            .await?
            .ok_or(Error::NotFound)
    }

    /// A new thread that continues from the message `seq` of this one.
    pub async fn fork_thread(&self, thread_id: i64, seq: u64) -> Result<Thread> {
        self.thread(thread_id).await?;
        self.db()
            .fork_thread(thread_id, seq)
            .await?
            .ok_or(Error::NotFound)
    }

    /// Remember how far a device has read a thread.
    pub async fn mark_read(&self, device: &str, thread_id: i64, seq: u64) -> Result<()> {
        self.thread(thread_id).await?;
        Ok(self.db().mark_read(device, thread_id, seq).await?)
    }

    /// How far a device has read a thread.
    pub async fn read_mark(&self, device: &str, thread_id: i64) -> Result<u64> {
        Ok(self.db().read_mark(device, thread_id).await?)
    }

    /// Put an emoji on the answer that starts at `target_seq` (or take it
    /// off). It is only an event of the thread: no model ever sees it.
    pub async fn react(
        &self,
        thread_id: i64,
        target_seq: u64,
        emoji: &str,
        on: bool,
    ) -> Result<()> {
        let thread = self.thread(thread_id).await?;
        let emoji = emoji.trim();
        if emoji.is_empty() || emoji.chars().count() > MAX_EMOJI_CHARS {
            return Err(Error::invalid("bad_emoji"));
        }
        let at = self
            .db()
            .thread_range(thread_id, target_seq, target_seq + 1)
            .await?;
        if !at.iter().any(|e| e.data.kind == "turn.started") {
            return Err(Error::NotFound);
        }
        let body = json!({ "target_seq": target_seq, "emoji": emoji, "on": on });
        let mut e = NewEvent::new("chat.reaction", "user", body.to_string());
        e.bot_id = Some(thread.bot_id);
        e.thread_id = Some(thread.id);
        self.db().append(e).await?;
        Ok(())
    }

    /// Messages containing `q`, newest first.
    pub async fn search(&self, q: &str, bot_id: Option<i64>, limit: u32) -> Result<Vec<SearchHit>> {
        Ok(self.db().search_messages(q, bot_id, limit).await?)
    }

    /// Threads whose name contains `q`, most recently active first.
    pub async fn search_names(
        &self,
        q: &str,
        bot_id: Option<i64>,
        limit: u32,
    ) -> Result<Vec<TitleHit>> {
        Ok(self.db().search_titles(q, bot_id, limit).await?)
    }

    /// The events a thread's prompt is built from: what it inherited from
    /// the threads it was forked from, then its own, oldest first.
    pub(crate) async fn prompt_history(&self, thread: &Thread) -> Result<Vec<Event>> {
        let mut parts = vec![self.db().thread_history(thread.id).await?];
        let mut link = thread.forked_from;
        while let Some(l) = link {
            parts.push(self.db().thread_history_upto(l.thread_id, l.seq).await?);
            link = self
                .db()
                .get_thread(l.thread_id)
                .await?
                .and_then(|t| t.forked_from);
        }
        parts.reverse();
        Ok(parts.into_iter().flatten().collect())
    }

    /// [`Agent::prompt_history`] without what the newest summary replaced: the builder
    /// skips those events anyway, so a long thread is not read whole at every step.
    pub(crate) async fn prompt_recent(&self, thread: &Thread) -> Result<Vec<Event>> {
        let floor = self.db().prompt_floor(thread.id).await?;
        if floor == 0 {
            return self.prompt_history(thread).await;
        }
        let mut parts = vec![self.db().thread_range(thread.id, floor, u64::MAX).await?];
        let mut link = thread.forked_from;
        while let Some(l) = link {
            if l.seq < floor {
                break;
            }
            parts.push(
                self.db()
                    .thread_range(l.thread_id, floor, l.seq + 1)
                    .await?,
            );
            link = self
                .db()
                .get_thread(l.thread_id)
                .await?
                .and_then(|t| t.forked_from);
        }
        parts.reverse();
        Ok(parts.into_iter().flatten().collect())
    }

    /// What a forked thread shows above its own messages: the history it
    /// copied (nothing in it is running) and where it came from.
    pub(crate) async fn inherited(&self, thread: &Thread) -> Result<(Vec<Item>, Option<ForkInfo>)> {
        let Some(link) = thread.forked_from else {
            return Ok((Vec::new(), None));
        };
        let own = self.db().thread_history(thread.id).await?;
        let mut all = self.prompt_history(thread).await?;
        all.truncate(all.len() - own.len());
        let mut items = project(&all);
        for item in &mut items {
            if let Item::Bot { status, .. } = item
                && *status == Status::Running
            {
                *status = Status::Done;
            }
        }
        let title = self
            .db()
            .get_thread(link.thread_id)
            .await?
            .map(|t| t.title().to_owned())
            .unwrap_or_default();
        let info = ForkInfo {
            thread_id: link.thread_id,
            title,
            seq: link.seq,
        };
        Ok((items, Some(info)))
    }
}

#[cfg(test)]
#[path = "manage_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "manage_recent_tests.rs"]
mod recent_tests;
