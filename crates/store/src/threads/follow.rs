//! What a conversation waits to come back to by itself: a time the Bot set for a look (`check`), or another try after
//! the model service failed (`retry`). Kept as events, so a restart forgets none and nothing runs while waiting.

use rusqlite::params;
use serde_json::Value;

use crate::error::Result;
use crate::events::{COLUMNS, from_row};
use crate::{Db, Event};

/// One time a conversation comes back by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Follow {
    /// The `follow.set` event.
    pub seq: u64,
    /// The conversation.
    pub thread_id: i64,
    /// `check` or `retry`.
    pub why: String,
    /// When it was set (ms).
    pub set_ms: i64,
    /// When it is due (ms).
    pub due_ms: i64,
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn follow_of(e: &Event) -> Option<Follow> {
    let b = body(e);
    Some(Follow {
        seq: e.seq,
        thread_id: e.data.thread_id?,
        why: b.get("why")?.as_str()?.to_owned(),
        set_ms: e.at_ms,
        due_ms: b.get("due_ms")?.as_i64()?,
    })
}

impl Db {
    /// Every conversation's times to come back, the earliest first. The newest one of a kind replaces the ones before
    /// it, and a retry is over once anything else happened: a message, or a turn.
    pub async fn pending_follows(&self) -> Result<Vec<Follow>> {
        let events = self
            .read(|conn| {
                let cols = COLUMNS
                    .split(',')
                    .map(|c| format!("e.{}", c.trim()))
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut stmt = conn.prepare(&format!(
                    "SELECT {cols} FROM events e JOIN threads t ON t.id = e.thread_id
                     WHERE e.kind IN ('follow.set', 'follow.ended') AND t.deleted_ms IS NULL ORDER BY e.seq"
                ))?;
                let rows = stmt.query_map([], from_row)?;
                Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
            })
            .await?;
        let mut open = std::collections::BTreeMap::new();
        for e in &events {
            if e.data.kind == "follow.set" {
                if let Some(f) = follow_of(e) {
                    open.insert((f.thread_id, f.why.clone()), f);
                }
            } else if let (Some(t), Some(why)) = (e.data.thread_id, body(e)["why"].as_str()) {
                open.remove(&(t, why.to_owned()));
            }
        }
        let mut left = Vec::new();
        for f in open.into_values() {
            if f.why != "retry" || !self.happened_since(f.thread_id, f.seq).await? {
                left.push(f);
            }
        }
        left.sort_by_key(|f| (f.due_ms, f.seq));
        Ok(left)
    }

    /// Whether the person wrote or a turn began in the conversation after `seq`.
    async fn happened_since(&self, thread_id: i64, seq: u64) -> Result<bool> {
        let seq = i64::try_from(seq).unwrap_or(i64::MAX);
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT EXISTS (SELECT 1 FROM events WHERE thread_id = ?1 AND seq > ?2
                 AND kind IN ('chat.user', 'interject.queued', 'turn.started'))",
                params![thread_id, seq],
                |r| r.get(0),
            )?)
        })
        .await
    }

    /// How many times of the kind `why` were set in the conversation after `since`.
    pub async fn follows_set(&self, thread_id: i64, why: &str, since: u64) -> Result<usize> {
        let set = self
            .thread_events_of_kind(thread_id, "follow.set", since, u64::MAX)
            .await?;
        Ok(set.iter().filter(|e| body(e)["why"] == why).count())
    }

    /// Whether someone waits for this conversation's answer right now, a Bot that asked it or a workflow's card:
    /// it must answer in this turn, and cannot come back to it later.
    pub async fn answers_another(&self, thread_id: i64) -> Result<bool> {
        if self.thread_in_flow(thread_id).await? {
            return Ok(true);
        }
        self.asked_by_a_bot(thread_id).await
    }

    /// Whether the newest message of the conversation was another Bot's question.
    pub async fn asked_by_a_bot(&self, thread_id: i64) -> Result<bool> {
        let Some(said) = self.last_user_seq(thread_id).await? else {
            return Ok(false);
        };
        let got = self
            .thread_events_of_kind(thread_id, "chat.user", said, said)
            .await?;
        Ok(got.iter().any(|e| body(e)["asked_by"].is_object()))
    }

    /// When a Bot was last asked to repair workflow `flow` (ms).
    pub async fn last_flow_repair(&self, flow: i64) -> Result<Option<i64>> {
        let events = self
            .read(|conn| {
                let mut stmt = conn.prepare(&format!(
                    "SELECT {COLUMNS} FROM events WHERE kind = 'flow.repair' ORDER BY seq DESC"
                ))?;
                let rows = stmt.query_map([], from_row)?;
                Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
            })
            .await?;
        Ok(events
            .iter()
            .find(|e| body(e)["flow_id"].as_i64() == Some(flow))
            .map(|e| e.at_ms))
    }
}

#[cfg(test)]
#[path = "follow_tests.rs"]
mod tests;
