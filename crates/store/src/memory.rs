//! Memory notes: the notes and their versions (the source of truth), and the
//! chunks, links, sources and full-text rows made from them (FR-mem-1..9).
//!
//! The text of an index row is made by `anybot-memory` (OpenCC, two-character
//! grams) and handed in; this file only stores it. Reads and searches are in
//! `memory/query.rs`.

#[cfg(test)]
mod bug_props_tests;
mod cursor;
mod pairs;
mod query;
mod similar;
#[cfg(test)]
mod tests;
mod vectors;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::Db;
use crate::error::Result;
use crate::events::{NewEvent, insert_in};
use crate::settings::now_ms;

pub use query::{ChunkHit, MemFilter, MemSource, MemStats, MemVersion, NoteLink};
pub use vectors::{ChunkVec, ToEmbed};

/// One note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemNote {
    /// Row id (the note number the Bot sees).
    pub id: i64,
    /// Title; links point at it.
    pub title: String,
    /// `person`, `project`, `topic` or `journal`.
    pub kind: String,
    /// `bot` (only its owner) or `all` (every Bot).
    pub scope: String,
    /// The Bot that owns it; `None` when the user made it for no Bot.
    pub owner_bot: Option<i64>,
    /// Who made it: `user` or `bot`.
    pub by: String,
    /// Put in the system prompt every turn.
    pub pinned: bool,
    /// How many times a search brought it up.
    pub uses: i64,
    /// When it was last brought up.
    pub used_ms: Option<i64>,
    /// Creation time.
    pub created_ms: i64,
    /// Last change.
    pub updated_ms: i64,
    /// When it was deleted (it stays 30 days).
    pub deleted_ms: Option<i64>,
    /// The current text (the last version).
    pub body: String,
    /// How many chunks it has.
    pub chunks: i64,
}

/// One section of a note: what a search finds and brings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemChunk {
    /// Row id (the section number the Bot sees).
    pub id: i64,
    /// The note it belongs to.
    pub note_id: i64,
    /// Order in the note.
    pub idx: i64,
    /// The nearest heading.
    pub heading: String,
    /// The text.
    pub body: String,
    /// Marked as no longer true.
    pub stale: bool,
}

/// A chunk to store, with the text its index row holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkIn {
    /// The nearest heading.
    pub heading: String,
    /// The text.
    pub body: String,
    /// Marked as no longer true.
    pub stale: bool,
    /// What the full-text index holds for it.
    pub index: String,
}

/// The message a change came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    /// Event number of the message.
    pub seq: i64,
    /// Its thread.
    pub thread_id: Option<i64>,
    /// Its Bot.
    pub bot_id: Option<i64>,
}

/// A note to write: new (`note_id` is `None`) or a new text of an old one.
#[derive(Debug, Clone)]
pub struct MemSave {
    /// The note to change, or `None` to make one.
    pub note_id: Option<i64>,
    /// New title (kept when `None` on a change; needed for a new note).
    pub title: Option<String>,
    /// Kind; `topic` for a new note when `None`.
    pub kind: Option<String>,
    /// Scope; `bot` for a new note when `None`.
    pub scope: Option<String>,
    /// Owner Bot of a new note.
    pub owner_bot: Option<i64>,
    /// Pinned; not pinned for a new note when `None`.
    pub pinned: Option<bool>,
    /// The whole text.
    pub body: String,
    /// `user` or `bot` for a new note.
    pub made_by: String,
    /// Who writes this version: `user` or `bot:<id>`.
    pub author: String,
    /// The message the change came from.
    pub from: Option<Origin>,
    /// Keep a version of this text; `false` only when the chunks are rebuilt: the note then stays as old as it was, and
    /// its new chunks came from the messages the old ones came from.
    pub new_version: bool,
    /// The chunks of `body`, in order.
    pub chunks: Vec<ChunkIn>,
    /// Titles `body` links to.
    pub links: Vec<String>,
}

/// The key two titles are compared by.
pub fn title_key(title: &str) -> String {
    title.trim().to_lowercase()
}

pub(super) fn note_from_row(r: &Row<'_>) -> rusqlite::Result<MemNote> {
    Ok(MemNote {
        id: r.get(0)?,
        title: r.get(1)?,
        kind: r.get(2)?,
        scope: r.get(3)?,
        owner_bot: r.get(4)?,
        by: r.get(5)?,
        pinned: r.get(6)?,
        uses: r.get(7)?,
        used_ms: r.get(8)?,
        created_ms: r.get(9)?,
        updated_ms: r.get(10)?,
        deleted_ms: r.get(11)?,
        body: r.get(12)?,
        chunks: r.get(13)?,
    })
}

/// The columns [`note_from_row`] reads.
pub(super) const NOTE_COLS: &str = "n.id, n.title, n.kind, n.scope, n.owner_bot, n.by, n.pinned, \
    n.uses, n.used_ms, n.created_ms, n.updated_ms, n.deleted_ms, \
    COALESCE((SELECT v.body FROM note_versions v WHERE v.note_id = n.id ORDER BY v.id DESC LIMIT 1), ''), \
    (SELECT COUNT(*) FROM note_chunks c WHERE c.note_id = n.id)";

pub(super) fn load_note(conn: &Connection, id: i64) -> Result<Option<MemNote>> {
    Ok(conn
        .query_row(
            &format!("SELECT {NOTE_COLS} FROM notes n WHERE n.id = ?1"),
            [id],
            note_from_row,
        )
        .optional()?)
}

fn write_fields(tx: &Transaction<'_>, s: &MemSave, now: i64) -> Result<i64> {
    if let Some(id) = s.note_id {
        tx.execute(
            "UPDATE notes SET title = COALESCE(?2, title), title_key = COALESCE(?3, title_key),
                 kind = COALESCE(?4, kind), scope = COALESCE(?5, scope),
                 pinned = COALESCE(?6, pinned), updated_ms = COALESCE(?7, updated_ms) WHERE id = ?1",
            params![
                id,
                s.title.as_deref().map(str::trim),
                s.title.as_deref().map(title_key),
                s.kind,
                s.scope,
                s.pinned,
                s.new_version.then_some(now)
            ],
        )?;
        return Ok(id);
    }
    let title = s.title.as_deref().unwrap_or("").trim();
    tx.execute(
        "INSERT INTO notes (title, title_key, kind, scope, owner_bot, by, pinned, created_ms, updated_ms)
         VALUES (?1, ?2, COALESCE(?3, 'topic'), COALESCE(?4, 'bot'), ?5, ?6, COALESCE(?7, 0), ?8, ?8)",
        params![
            title,
            title_key(title),
            s.kind,
            s.scope,
            s.owner_bot,
            s.made_by,
            s.pinned,
            now
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Replace the chunks of a note, keeping the id (and sources) of a chunk whose
/// text did not change. Returns the ids of the chunks that are new; with `inherit` they get the sources of the ones
/// that are gone.
fn write_chunks(
    tx: &Transaction<'_>,
    note_id: i64,
    chunks: &[ChunkIn],
    inherit: bool,
) -> Result<Vec<i64>> {
    let mut old: Vec<(i64, String)> = {
        let mut stmt =
            tx.prepare("SELECT id, body FROM note_chunks WHERE note_id = ?1 ORDER BY idx")?;
        let rows = stmt.query_map([note_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut fresh = Vec::new();
    for (idx, c) in chunks.iter().enumerate() {
        let idx = i64::try_from(idx).unwrap_or(i64::MAX);
        let same = old.iter().position(|(_, b)| *b == c.body);
        let id = if let Some(at) = same {
            let (id, _) = old.remove(at);
            tx.execute(
                "UPDATE note_chunks SET idx = ?2, heading = ?3, stale = ?4 WHERE id = ?1",
                params![id, idx, c.heading, c.stale],
            )?;
            id
        } else {
            tx.execute(
                "INSERT INTO note_chunks (note_id, idx, heading, body, stale) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![note_id, idx, c.heading, c.body, c.stale],
            )?;
            let id = tx.last_insert_rowid();
            fresh.push(id);
            id
        };
        tx.execute("DELETE FROM note_fts WHERE rowid = ?1", [id])?;
        tx.execute(
            "INSERT INTO note_fts (rowid, body) VALUES (?1, ?2)",
            params![id, c.index],
        )?;
    }
    for (id, _) in old {
        for new in fresh.iter().filter(|_| inherit) {
            tx.execute(
                "INSERT OR IGNORE INTO chunk_sources (chunk_id, message_seq, thread_id, bot_id)
                 SELECT ?1, message_seq, thread_id, bot_id FROM chunk_sources WHERE chunk_id = ?2",
                [*new, id],
            )?;
        }
        tx.execute("DELETE FROM note_fts WHERE rowid = ?1", [id])?;
        tx.execute("DELETE FROM note_chunks WHERE id = ?1", [id])?;
    }
    Ok(fresh)
}

fn write_links(tx: &Transaction<'_>, note_id: i64, links: &[String]) -> Result<()> {
    tx.execute("DELETE FROM note_links WHERE note_id = ?1", [note_id])?;
    for title in links {
        tx.execute(
            "INSERT OR IGNORE INTO note_links (note_id, target_key, target_title) VALUES (?1, ?2, ?3)",
            params![note_id, title_key(title), title.trim()],
        )?;
    }
    Ok(())
}

fn save_in(tx: &Transaction<'_>, s: &MemSave) -> Result<i64> {
    let now = now_ms();
    let id = write_fields(tx, s, now)?;
    if s.new_version {
        let last: Option<String> = tx
            .query_row(
                "SELECT body FROM note_versions WHERE note_id = ?1 ORDER BY id DESC LIMIT 1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if last.as_deref() != Some(s.body.as_str()) {
            tx.execute(
                "INSERT INTO note_versions (note_id, body, by, message_seq, created_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, s.body, s.author, s.from.map(|f| f.seq), now],
            )?;
        }
    }
    let fresh = write_chunks(tx, id, &s.chunks, !s.new_version)?;
    if let Some(from) = s.from {
        for chunk in fresh {
            tx.execute(
                "INSERT OR IGNORE INTO chunk_sources (chunk_id, message_seq, thread_id, bot_id) VALUES (?1, ?2, ?3, ?4)",
                params![chunk, from.seq, from.thread_id, from.bot_id],
            )?;
        }
    }
    write_links(tx, id, &s.links)?;
    changed(tx, id)?;
    Ok(id)
}

/// Tell the open pages that a note changed.
fn changed(tx: &Transaction<'_>, note_id: i64) -> Result<()> {
    let body = serde_json::json!({ "note_id": note_id });
    insert_in(
        tx,
        &NewEvent::new("memory.changed", "user", body.to_string()),
    )?;
    Ok(())
}

impl Db {
    /// Write a note and everything made from it in one step; the note as it is now.
    pub async fn memory_save(&self, s: MemSave) -> Result<MemNote> {
        let note = self
            .write(move |conn| {
                let tx = conn.transaction()?;
                let id = save_in(&tx, &s)?;
                tx.commit()?;
                load_note(conn, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows.into())
            })
            .await;
        self.memory_bump();
        note
    }

    /// Put a note in 「最近刪除」 (it is gone for good after 30 days).
    pub async fn memory_delete(&self, id: i64) -> Result<bool> {
        let done = self
            .write(move |c| {
                let tx = c.transaction()?;
                let n = tx.execute(
                    "UPDATE notes SET deleted_ms = ?2 WHERE id = ?1 AND deleted_ms IS NULL",
                    params![id, now_ms()],
                )?;
                if n > 0 {
                    changed(&tx, id)?;
                }
                tx.commit()?;
                Ok(n > 0)
            })
            .await;
        self.memory_bump();
        done
    }

    /// Bring a deleted note back; `false` when its title was taken meanwhile.
    pub async fn memory_restore(&self, id: i64) -> Result<bool> {
        let done = self.write(move |c| {
            let tx = c.transaction()?;
            let n = tx
                .execute(
                    "UPDATE notes SET deleted_ms = NULL, updated_ms = ?2 WHERE id = ?1 AND deleted_ms IS NOT NULL",
                    params![id, now_ms()],
                )
                .unwrap_or(0);
            if n > 0 {
                changed(&tx, id)?;
            }
            tx.commit()?;
            Ok(n > 0)
        })
        .await;
        self.memory_bump();
        done
    }

    /// Remove for good what was deleted before `before_ms`; how many notes.
    pub async fn memory_purge(&self, before_ms: i64) -> Result<usize> {
        let gone = self
            .write(move |c| {
                c.execute(
                    "DELETE FROM note_fts WHERE rowid IN (SELECT c.id FROM note_chunks c
                 JOIN notes n ON n.id = c.note_id WHERE n.deleted_ms < ?1)",
                    [before_ms],
                )?;
                Ok(c.execute("DELETE FROM notes WHERE deleted_ms < ?1", [before_ms])?)
            })
            .await;
        self.memory_bump();
        gone
    }

    /// Empty the full-text index (it is made again from the notes).
    pub async fn memory_clear_index(&self) -> Result<()> {
        self.write(|c| {
            c.execute("DELETE FROM note_fts", [])?;
            Ok(())
        })
        .await
    }

    /// How many times the notes have changed since the program started; it goes up
    /// after a save, delete, restore or purge is committed, so whatever was worked
    /// out from the notes (the vectors) can tell it is behind.
    pub fn memory_generation(&self) -> u64 {
        *self.inner.memory_gen.borrow()
    }

    /// Be told whenever [`Db::memory_generation`] goes up.
    pub fn memory_changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.inner.memory_gen.subscribe()
    }

    fn memory_bump(&self) {
        self.inner.memory_gen.send_modify(|g| *g += 1);
    }

    /// Count that a search brought these notes up.
    pub async fn memory_touch(&self, ids: Vec<i64>) -> Result<()> {
        self.write(move |c| {
            for id in ids {
                c.execute(
                    "UPDATE notes SET uses = uses + 1, used_ms = ?2 WHERE id = ?1",
                    params![id, now_ms()],
                )?;
            }
            Ok(())
        })
        .await
    }
}
