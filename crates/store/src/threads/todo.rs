//! Work written down but not begun (「還沒做」 of the 「現在」 page): a conversation whose words are
//! still a draft. It is nothing of its own, so it begins by sending the draft like any message.

use rusqlite::params;
use serde_json::json;

use super::Thread;
use super::manage::{insert_thread_in, load};
use crate::error::Result;
use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// One conversation that has not begun, or was put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoThread {
    /// The conversation.
    pub thread_id: i64,
    /// Its Bot (or group chat).
    pub bot_id: i64,
    /// Its title; empty until it has one.
    pub title: String,
    /// The draft: what to send to begin.
    pub text: String,
    /// Something was asked in it before: the person stopped that and put it back.
    pub begun: bool,
    /// When the draft was last changed.
    pub changed_ms: i64,
    /// The project folder it works in.
    pub project_dir: Option<String>,
}

impl Db {
    /// A new conversation that waits with `text` as its draft, in the project folder `dir` if there
    /// is one. `None` if there is no such Bot.
    pub async fn create_todo(
        &self,
        bot_id: i64,
        dir: Option<String>,
        text: String,
    ) -> Result<Option<Thread>> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let Some(t) = insert_thread_in(&tx, bot_id)? else {
                return Ok(None);
            };
            tx.execute(
                "UPDATE threads SET project_dir = ?1 WHERE id = ?2",
                params![dir, t.id],
            )?;
            tx.execute(
                "INSERT INTO drafts (thread_id, text, updated_ms) VALUES (?1, ?2, ?3)",
                params![t.id, text, now_ms()],
            )?;
            let mut e = NewEvent::new("thread.planned", "user", json!({}).to_string());
            e.bot_id = Some(bot_id);
            e.thread_id = Some(t.id);
            let (seq, _) = insert_in(&tx, &e)?;
            let made = load(&tx, t.id)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(made)
        })
        .await
    }

    /// Every conversation with a draft in which nothing was asked yet, or whose last work the person
    /// stopped; the newest first. Deleted and archived ones never count.
    pub async fn todo_threads(&self) -> Result<Vec<TodoThread>> {
        self.read(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT t.id, t.bot_id, COALESCE(NULLIF(t.title_custom, ''), t.title_auto),
                        d.text, d.updated_ms, t.project_dir, k.id IS NOT NULL
                 FROM drafts d JOIN threads t ON t.id = d.thread_id
                 LEFT JOIN tasks k ON k.id = (SELECT MAX(id) FROM tasks WHERE thread_id = t.id)
                 WHERE t.deleted_ms IS NULL AND t.archived_ms IS NULL
                   AND (k.id IS NULL OR k.status = 'stopped')
                 ORDER BY t.id DESC",
            )?;
            let all = stmt
                .query_map([], |r| {
                    Ok(TodoThread {
                        thread_id: r.get(0)?,
                        bot_id: r.get(1)?,
                        title: r.get(2)?,
                        text: r.get(3)?,
                        changed_ms: r.get(4)?,
                        project_dir: r.get(5)?,
                        begun: r.get(6)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            // a box with only spaces in it says nothing to do
            Ok(all
                .into_iter()
                .filter(|t| !t.text.trim().is_empty())
                .collect())
        })
        .await
    }
}

#[cfg(test)]
#[path = "todo_tests.rs"]
mod tests;
