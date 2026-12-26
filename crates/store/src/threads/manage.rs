//! Making, renaming, archiving and deleting threads.

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Value, json};

use super::{THREAD_COLUMNS, Thread, thread_row};
use crate::error::{Error, Result};
use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// Longest custom title, in characters.
pub const MAX_TITLE_CHARS: usize = 40;

/// Insert a thread for a Bot that exists and is not deleted.
pub(super) fn insert_thread(conn: &mut Connection, bot_id: i64) -> Result<Option<Thread>> {
    insert_thread_in(conn, bot_id)
}

/// [`insert_thread`], inside a transaction.
pub(super) fn insert_thread_in(conn: &Connection, bot_id: i64) -> Result<Option<Thread>> {
    let known = conn
        .query_row(
            "SELECT 1 FROM bots WHERE id = ?1 AND deleted_ms IS NULL",
            [bot_id],
            |_| Ok(()),
        )
        .optional()?;
    if known.is_none() {
        return Ok(None);
    }
    let now = now_ms();
    conn.execute(
        "INSERT INTO threads (bot_id, created_ms, updated_ms) VALUES (?1, ?2, ?2)",
        params![bot_id, now],
    )?;
    load(conn, conn.last_insert_rowid())
}

pub(super) fn load(conn: &Connection, id: i64) -> Result<Option<Thread>> {
    Ok(conn
        .query_row(
            &format!("SELECT {THREAD_COLUMNS} FROM threads WHERE id = ?1"),
            [id],
            thread_row,
        )
        .optional()?)
}

/// Run `change` on the thread and log `kind` in one transaction. `None` if
/// the thread does not exist or is deleted.
fn changed(
    conn: &mut Connection,
    notify: &tokio::sync::broadcast::Sender<u64>,
    id: i64,
    kind: &str,
    body: &Value,
    change: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<Option<Thread>> {
    let tx = conn.transaction()?;
    let Some(t) = load(&tx, id)?.filter(|t| t.deleted_ms.is_none()) else {
        return Ok(None);
    };
    tx.execute(change, args)?;
    logged(tx, notify, &t, kind, body)
}

/// Log `kind` for the thread, commit, and give it as it is now.
fn logged(
    tx: Transaction<'_>,
    notify: &tokio::sync::broadcast::Sender<u64>,
    t: &Thread,
    kind: &str,
    body: &Value,
) -> Result<Option<Thread>> {
    let mut e = NewEvent::new(kind, "user", body.to_string());
    e.bot_id = Some(t.bot_id);
    e.thread_id = Some(t.id);
    let (seq, _) = insert_in(&tx, &e)?;
    let out = load(&tx, t.id)?;
    tx.commit()?;
    let _ = notify.send(seq);
    Ok(out)
}

/// A custom title as stored: trimmed, one line, at most 40 characters.
fn clean_title(title: &str) -> Result<Option<String>> {
    let t = title.trim();
    if t.chars().count() > MAX_TITLE_CHARS || t.contains(['\n', '\r']) {
        return Err(Error::BadTitle);
    }
    Ok((!t.is_empty()).then(|| t.to_owned()))
}

impl Db {
    /// The conversation of `bot_id` that holds the questions `asker` puts to
    /// it: the one not deleted, else a new one titled `title`. `None` if
    /// `bot_id` does not exist.
    pub async fn asked_thread(
        &self,
        bot_id: i64,
        asker: i64,
        title: String,
    ) -> Result<Option<Thread>> {
        self.write(move |conn| {
            let found = conn
                .query_row(
                    &format!(
                        "SELECT {THREAD_COLUMNS} FROM threads
                         WHERE bot_id = ?1 AND asked_by_bot = ?2 AND deleted_ms IS NULL
                         ORDER BY id LIMIT 1"
                    ),
                    params![bot_id, asker],
                    thread_row,
                )
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
            let Some(t) = insert_thread(conn, bot_id)? else {
                return Ok(None);
            };
            conn.execute(
                "UPDATE threads SET asked_by_bot = ?1, title_custom = ?2 WHERE id = ?3",
                params![asker, title, t.id],
            )?;
            load(conn, t.id)
        })
        .await
    }

    /// A new, empty thread for the Bot. `None` if there is no such Bot.
    pub async fn create_thread(&self, bot_id: i64) -> Result<Option<Thread>> {
        self.write(move |conn| insert_thread(conn, bot_id)).await
    }

    /// A new, independent thread for `bot_id` with an initial custom title
    /// (trimmed, single-line, capped at `MAX_TITLE_CHARS`). Leaves `asked_by_bot`
    /// unset so it never collides with [`Self::asked_thread`] (`INV-ask-1`).
    pub async fn create_titled_thread(&self, bot_id: i64, title: String) -> Result<Option<Thread>> {
        let single_line: String = title
            .replace(['\r', '\n'], " ")
            .trim()
            .chars()
            .take(MAX_TITLE_CHARS)
            .collect();
        self.write(move |conn| {
            let Some(t) = insert_thread(conn, bot_id)? else {
                return Ok(None);
            };
            if !single_line.is_empty() {
                conn.execute(
                    "UPDATE threads SET title_custom = ?1 WHERE id = ?2",
                    params![single_line, t.id],
                )?;
            }
            load(conn, t.id)
        })
        .await
    }

    /// A new thread whose history is `source`'s messages up to and including
    /// `seq`. The source is untouched. `None` if the source does not exist,
    /// is deleted, or has no such event.
    pub async fn fork_thread(&self, source: i64, seq: u64) -> Result<Option<Thread>> {
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let Some(src) = load(&tx, source)?.filter(|t| t.deleted_ms.is_none()) else {
                return Ok(None);
            };
            let own = tx
                .query_row(
                    "SELECT 1 FROM events WHERE seq = ?1 AND thread_id = ?2",
                    params![seq, source],
                    |_| Ok(()),
                )
                .optional()?;
            if own.is_none() {
                return Ok(None);
            }
            let now = now_ms();
            tx.execute(
                "INSERT INTO threads (bot_id, created_ms, updated_ms, forked_from_thread, forked_from_seq, project_dir)
                 VALUES (?1, ?2, ?2, ?3, ?4, ?5)",
                params![src.bot_id, now, source, seq, src.project_dir],
            )?;
            let id = tx.last_insert_rowid();
            let mut e = NewEvent::new(
                "thread.forked",
                "user",
                json!({ "from_thread": source, "from_seq": seq }).to_string(),
            );
            e.bot_id = Some(src.bot_id);
            e.thread_id = Some(id);
            insert_in(&tx, &e)?;
            let out = load(&tx, id)?;
            tx.commit()?;
            Ok(out)
        })
        .await
    }

    /// Set (or with an empty title, clear) the title the user gave.
    /// `None` if there is no such thread.
    pub async fn rename_thread(&self, id: i64, title: &str) -> Result<Option<Thread>> {
        let custom = clean_title(title)?;
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let body = json!({ "title": custom });
            changed(
                conn,
                &notify,
                id,
                "thread.renamed",
                &body,
                "UPDATE threads SET title_custom = ?2 WHERE id = ?1",
                &[&id, &custom],
            )
        })
        .await
    }

    /// Store the model's title and log `thread.titled`.
    pub async fn set_auto_title(&self, id: i64, title: &str) -> Result<Option<Thread>> {
        let title = title.to_owned();
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let body = json!({ "title": title });
            changed(
                conn,
                &notify,
                id,
                "thread.titled",
                &body,
                "UPDATE threads SET title_auto = ?2 WHERE id = ?1",
                &[&id, &title],
            )
        })
        .await
    }

    /// Archive or restore a thread. `None` if there is no such thread.
    pub async fn set_archived(&self, id: i64, archived: bool) -> Result<Option<Thread>> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let at = archived.then(now_ms);
            let kind = if archived {
                "thread.archived"
            } else {
                "thread.restored"
            };
            changed(
                conn,
                &notify,
                id,
                kind,
                &json!({}),
                "UPDATE threads SET archived_ms = ?2 WHERE id = ?1",
                &[&id, &at],
            )
        })
        .await
    }

    /// Delete a thread from lists and search. Its events stay. `false` if
    /// there is no such thread.
    pub async fn delete_thread(&self, id: i64) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let at = now_ms();
            let done = changed(
                conn,
                &notify,
                id,
                "thread.deleted",
                &json!({}),
                "UPDATE threads SET deleted_ms = ?2 WHERE id = ?1",
                &[&id, &at],
            )?;
            Ok(done.is_some())
        })
        .await
    }

    /// Take a deletion back. `None` if there is no such deleted thread, or
    /// its Bot is gone.
    pub async fn undelete_thread(&self, id: i64) -> Result<Option<Thread>> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let back = tx.execute(
                "UPDATE threads SET deleted_ms = NULL WHERE id = ?1 AND deleted_ms IS NOT NULL
                 AND EXISTS(SELECT 1 FROM bots b WHERE b.id = bot_id AND b.deleted_ms IS NULL)",
                [id],
            )?;
            match load(&tx, id)? {
                Some(t) if back == 1 => logged(tx, &notify, &t, "thread.restored", &json!({})),
                _ => Ok(None),
            }
        })
        .await
    }
}

#[cfg(test)]
#[path = "manage_tests.rs"]
mod tests;
