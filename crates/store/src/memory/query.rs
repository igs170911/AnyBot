//! Reading memory: lists, one note, its chunks, versions, links and sources, and the full-text search.

use rusqlite::{OptionalExtension, Row, params};

use super::{MemChunk, MemNote, NOTE_COLS, load_note, note_from_row, title_key};
use crate::Db;
use crate::error::Result;

/// A note is seen by a Bot when it is for all Bots or the Bot's own;
/// `?1 IS NULL` (the user) sees every note.
pub(super) const VISIBLE: &str = "(?1 IS NULL OR n.scope = 'all' OR n.owner_bot = ?1)";

/// What the notes list is cut by (FR-mem-31).
#[derive(Debug, Clone, Default)]
pub struct MemFilter {
    /// Only this kind.
    pub kind: Option<String>,
    /// Only this scope.
    pub scope: Option<String>,
    /// Only pinned (or only not pinned) notes.
    pub pinned: Option<bool>,
    /// Only what `user` or a `bot` made.
    pub by: Option<String>,
    /// The deleted notes instead of the live ones.
    pub deleted: bool,
    /// Only what this Bot sees.
    pub bot: Option<i64>,
    /// At most this many, the latest changed ones; `None` for all of them.
    pub limit: Option<usize>,
}

/// A chunk a search found.
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkHit {
    /// The chunk.
    pub chunk: MemChunk,
    /// Title of its note.
    pub title: String,
    /// Kind of its note.
    pub kind: String,
    /// Scope of its note.
    pub scope: String,
    /// Its note is pinned.
    pub pinned: bool,
    /// Last change of its note.
    pub updated_ms: i64,
    /// FTS5 rank (lower is better); 0 when not from the text search.
    pub rank: f64,
}

/// One version of a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemVersion {
    /// Row id.
    pub id: i64,
    /// The text.
    pub body: String,
    /// `user` or `bot:<id>`.
    pub author: String,
    /// The message the change came from.
    pub message_seq: Option<i64>,
    /// When.
    pub created_ms: i64,
}

/// A `[[link]]` of a note; `target` is the note it reaches, if there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteLink {
    /// The title written in the link.
    pub title: String,
    /// The live note with that title.
    pub target: Option<i64>,
}

/// A message a chunk came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemSource {
    /// The chunk.
    pub chunk_id: i64,
    /// Event number of the message.
    pub message_seq: i64,
    /// Its thread.
    pub thread_id: Option<i64>,
    /// Its Bot.
    pub bot_id: Option<i64>,
}

/// How much memory there is (FR-mem-34).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemStats {
    /// Live notes.
    pub notes: i64,
    /// Their chunks.
    pub chunks: i64,
    /// Pinned notes.
    pub pinned: i64,
    /// Deleted notes still kept.
    pub deleted: i64,
}

fn chunk_from_row(r: &Row<'_>) -> rusqlite::Result<MemChunk> {
    Ok(MemChunk {
        id: r.get(0)?,
        note_id: r.get(1)?,
        idx: r.get(2)?,
        heading: r.get(3)?,
        body: r.get(4)?,
        stale: r.get(5)?,
    })
}

const CHUNK_COLS: &str = "c.id, c.note_id, c.idx, c.heading, c.body, c.stale";

/// Chunk columns, then the note's title, kind, scope, pinned, updated, then the rank.
pub(super) fn hit_from_row(r: &Row<'_>) -> rusqlite::Result<ChunkHit> {
    Ok(ChunkHit {
        chunk: chunk_from_row(r)?,
        title: r.get(6)?,
        kind: r.get(7)?,
        scope: r.get(8)?,
        pinned: r.get(9)?,
        updated_ms: r.get(10)?,
        rank: r.get(11)?,
    })
}

pub(super) const HIT_COLS: &str = "c.id, c.note_id, c.idx, c.heading, c.body, c.stale, n.title, n.kind, n.scope, n.pinned, n.updated_ms";

impl Db {
    /// One note, deleted or not.
    pub async fn memory_note(&self, id: i64) -> Result<Option<MemNote>> {
        self.read(move |c| load_note(c, id)).await
    }

    /// The live note called `title` that `bot` sees (its own before a shared one).
    pub async fn memory_find(&self, title: &str, bot: Option<i64>) -> Result<Option<MemNote>> {
        let key = title_key(title);
        self.read(move |c| {
            let sql = format!(
                "SELECT {NOTE_COLS} FROM notes n WHERE n.title_key = ?2 AND n.deleted_ms IS NULL AND {VISIBLE}
                 ORDER BY (n.owner_bot IS ?1) DESC, n.id LIMIT 1"
            );
            Ok(c.query_row(&sql, params![bot, key], note_from_row).optional()?)
        })
        .await
    }

    /// The notes of the list, latest change first.
    pub async fn memory_list(&self, f: MemFilter) -> Result<Vec<MemNote>> {
        self.read(move |c| {
            let sql = format!(
                "SELECT {NOTE_COLS} FROM notes n
                 WHERE n.id IN (SELECT n.id FROM notes n
                     WHERE (n.deleted_ms IS NOT NULL) = ?2 AND {VISIBLE}
                       AND (?3 IS NULL OR n.kind = ?3) AND (?4 IS NULL OR n.scope = ?4)
                       AND (?5 IS NULL OR n.pinned = ?5) AND (?6 IS NULL OR n.by = ?6)
                     ORDER BY n.updated_ms DESC, n.id DESC LIMIT ?7)
                 ORDER BY n.updated_ms DESC, n.id DESC"
            );
            // the text of a note is only read for the ones that are given
            let most = f.limit.map_or(-1, |n| i64::try_from(n).unwrap_or(i64::MAX));
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt.query_map(
                params![f.bot, f.deleted, f.kind, f.scope, f.pinned, f.by, most],
                note_from_row,
            )?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// The links in the notes `bot` sees, each once: what a link it posts is compared with (INV-post-1).
    pub async fn note_links(&self, bot: i64) -> Result<Vec<String>> {
        let notes = self
            .memory_list(MemFilter {
                bot: Some(bot),
                ..MemFilter::default()
            })
            .await?;
        let all = notes
            .iter()
            .flat_map(|n| anybot_core::links::links(&n.body));
        let once: std::collections::BTreeSet<&str> = all.collect();
        Ok(once.into_iter().map(str::to_owned).collect())
    }

    /// The notes put in every prompt of `bot`: pinned ones and the ones for
    /// all Bots (「關於你」), latest change first (FR-mem-17).
    pub async fn memory_always(&self, bot: i64) -> Result<Vec<MemNote>> {
        self.read(move |c| {
            let sql = format!(
                "SELECT {NOTE_COLS} FROM notes n
                 WHERE n.deleted_ms IS NULL AND {VISIBLE} AND (n.pinned = 1 OR n.scope = 'all')
                 ORDER BY n.updated_ms DESC, n.id DESC"
            );
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt.query_map(params![bot], note_from_row)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// The chunks of a note, in order.
    pub async fn memory_chunks(&self, note_id: i64) -> Result<Vec<MemChunk>> {
        self.read(move |c| {
            let sql = format!(
                "SELECT {CHUNK_COLS} FROM note_chunks c WHERE c.note_id = ?1 ORDER BY c.idx"
            );
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt.query_map([note_id], chunk_from_row)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// One chunk with the note it belongs to.
    pub async fn memory_chunk(&self, id: i64) -> Result<Option<MemChunk>> {
        self.read(move |c| {
            let sql = format!("SELECT {CHUNK_COLS} FROM note_chunks c WHERE c.id = ?1");
            Ok(c.query_row(&sql, [id], chunk_from_row).optional()?)
        })
        .await
    }

    /// The messages these chunks came from.
    pub async fn memory_sources(&self, chunk_ids: Vec<i64>) -> Result<Vec<MemSource>> {
        self.read(move |c| {
            let mut stmt = c.prepare(
                "SELECT chunk_id, message_seq, thread_id, bot_id FROM chunk_sources WHERE chunk_id = ?1 ORDER BY message_seq",
            )?;
            let mut out = Vec::new();
            for id in chunk_ids {
                let rows = stmt.query_map([id], |r| {
                    Ok(MemSource {
                        chunk_id: r.get(0)?,
                        message_seq: r.get(1)?,
                        thread_id: r.get(2)?,
                        bot_id: r.get(3)?,
                    })
                })?;
                for s in rows {
                    out.push(s?);
                }
            }
            Ok(out)
        })
        .await
    }

    /// The versions of a note, newest first.
    pub async fn memory_versions(&self, note_id: i64) -> Result<Vec<MemVersion>> {
        self.read(move |c| {
            let mut stmt = c.prepare(
                "SELECT id, body, by, message_seq, created_ms FROM note_versions WHERE note_id = ?1 ORDER BY id DESC",
            )?;
            let rows = stmt.query_map([note_id], |r| {
                Ok(MemVersion {
                    id: r.get(0)?,
                    body: r.get(1)?,
                    author: r.get(2)?,
                    message_seq: r.get(3)?,
                    created_ms: r.get(4)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// What a note links to; a link to no live note is 「待建立」.
    pub async fn memory_links(&self, note_id: i64) -> Result<Vec<NoteLink>> {
        self.read(move |c| {
            let mut stmt = c.prepare(
                "SELECT l.target_title, (SELECT t.id FROM notes t WHERE t.title_key = l.target_key
                        AND t.deleted_ms IS NULL ORDER BY t.id LIMIT 1)
                 FROM note_links l WHERE l.note_id = ?1 ORDER BY l.rowid",
            )?;
            let rows = stmt.query_map([note_id], |r| {
                Ok(NoteLink {
                    title: r.get(0)?,
                    target: r.get(1)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// The live notes that link to this one (id and title).
    pub async fn memory_backlinks(&self, note_id: i64) -> Result<Vec<(i64, String)>> {
        self.read(move |c| {
            let mut stmt = c.prepare(
                "SELECT n.id, n.title FROM notes me
                 JOIN note_links l ON l.target_key = me.title_key
                 JOIN notes n ON n.id = l.note_id AND n.deleted_ms IS NULL
                 WHERE me.id = ?1 AND n.id != me.id ORDER BY n.title",
            )?;
            let rows = stmt.query_map([note_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// The best `limit` chunks for an FTS5 `expr` among what `bot` sees (`None`: all).
    pub async fn memory_search_text(
        &self,
        expr: String,
        bot: Option<i64>,
        limit: usize,
    ) -> Result<Vec<ChunkHit>> {
        let limit = i64::try_from(limit).unwrap_or(30);
        self.read(move |c| {
            let sql = format!(
                "SELECT {HIT_COLS}, f.rank FROM note_fts f
                 JOIN note_chunks c ON c.id = f.rowid
                 JOIN notes n ON n.id = c.note_id
                 WHERE note_fts MATCH ?2 AND n.deleted_ms IS NULL AND {VISIBLE}
                 ORDER BY f.rank LIMIT ?3"
            );
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt.query_map(params![bot, expr, limit], hit_from_row)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// The first `per_note` chunks of every note linked with one of `note_ids`
    /// (in either direction), with the note that led there.
    pub async fn memory_linked_chunks(
        &self,
        note_ids: Vec<i64>,
        bot: Option<i64>,
        per_note: i64,
    ) -> Result<Vec<(i64, ChunkHit)>> {
        self.read(move |c| {
            let sql = format!(
                "SELECT {HIT_COLS}, 0.0 FROM note_chunks c JOIN notes n ON n.id = c.note_id
                 WHERE n.id = ?2 AND n.deleted_ms IS NULL AND {VISIBLE} AND c.idx < ?3 ORDER BY c.idx"
            );
            let mut stmt = c.prepare(&sql)?;
            let mut out = Vec::new();
            for from in note_ids {
                for to in neighbours(c, from)? {
                    let rows = stmt.query_map(params![bot, to, per_note], hit_from_row)?;
                    for hit in rows {
                        out.push((from, hit?));
                    }
                }
            }
            Ok(out)
        })
        .await
    }

    /// How much memory there is among the notes `bot` sees, limited to `scope` when given.
    pub async fn memory_stats(&self, bot: Option<i64>, scope: Option<String>) -> Result<MemStats> {
        self.read(move |c| {
            let sql = format!(
                "SELECT COALESCE(SUM(n.deleted_ms IS NULL), 0), COALESCE(SUM(n.deleted_ms IS NULL AND n.pinned = 1), 0),
                        COALESCE(SUM(n.deleted_ms IS NOT NULL), 0),
                        COALESCE(SUM((SELECT COUNT(*) FROM note_chunks k WHERE k.note_id = n.id AND n.deleted_ms IS NULL)), 0)
                 FROM notes n WHERE {VISIBLE} AND (?2 IS NULL OR n.scope = ?2)"
            );
            Ok(c.query_row(
                &sql,
                params![bot, scope],
                |r| {
                    Ok(MemStats {
                        notes: r.get(0)?,
                        pinned: r.get(1)?,
                        deleted: r.get(2)?,
                        chunks: r.get(3)?,
                    })
                },
            )?)
        })
        .await
    }

    /// The latest message of the person in a thread: what a note made now comes from.
    pub async fn memory_user_message(&self, thread_id: i64) -> Result<Option<i64>> {
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT MAX(seq) FROM events WHERE thread_id = ?1 AND kind = 'chat.user'",
                [thread_id],
                |r| r.get(0),
            )?)
        })
        .await
    }
}

/// The notes linked with `id`, out or in, that are live.
fn neighbours(c: &rusqlite::Connection, id: i64) -> Result<Vec<i64>> {
    let mut stmt = c.prepare(
        "SELECT t.id FROM note_links l JOIN notes t ON t.title_key = l.target_key AND t.deleted_ms IS NULL
         WHERE l.note_id = ?1
         UNION
         SELECT l.note_id FROM notes me JOIN note_links l ON l.target_key = me.title_key
         JOIN notes b ON b.id = l.note_id AND b.deleted_ms IS NULL WHERE me.id = ?1",
    )?;
    let rows = stmt.query_map([id], |r| r.get(0))?;
    Ok(rows
        .collect::<rusqlite::Result<Vec<i64>>>()?
        .into_iter()
        .filter(|n| *n != id)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::{ChunkIn, MemSave};
    use super::MemFilter;
    use crate::Db;
    use crate::test_support::temp_dir;

    fn note(title: &str, bot: i64, scope: &str, pinned: bool, text: &str) -> MemSave {
        MemSave {
            note_id: None,
            title: Some(title.into()),
            kind: Some("person".into()),
            scope: Some(scope.into()),
            owner_bot: Some(bot),
            pinned: Some(pinned),
            body: text.into(),
            made_by: "bot".into(),
            author: format!("bot:{bot}"),
            from: None,
            new_version: true,
            chunks: vec![ChunkIn {
                heading: title.into(),
                body: text.into(),
                stale: false,
                index: text.into(),
            }],
            links: vec![],
        }
    }

    #[tokio::test]
    async fn filters_cut_the_list_and_always_is_pinned_plus_shared() {
        let db = Db::open(&temp_dir("mem-query")).unwrap();
        db.memory_save(note("a", 1, "bot", true, "x"))
            .await
            .unwrap();
        db.memory_save(note("b", 1, "bot", false, "y"))
            .await
            .unwrap();
        db.memory_save(note("c", 2, "all", false, "z"))
            .await
            .unwrap();
        db.memory_save(note("d", 2, "bot", true, "w"))
            .await
            .unwrap();
        let f = |pinned| MemFilter {
            pinned,
            ..MemFilter::default()
        };
        assert_eq!(db.memory_list(f(None)).await.unwrap().len(), 4);
        assert_eq!(db.memory_list(f(Some(true))).await.unwrap().len(), 2);
        let two = MemFilter {
            limit: Some(2),
            ..MemFilter::default()
        };
        let whole = db.memory_list(f(None)).await.unwrap();
        assert_eq!(db.memory_list(two).await.unwrap(), whole[..2], "the latest");
        let mine = MemFilter {
            bot: Some(1),
            ..MemFilter::default()
        };
        assert_eq!(
            db.memory_list(mine).await.unwrap().len(),
            3,
            "its own and the shared one"
        );
        let titles: Vec<_> = db
            .memory_always(1)
            .await
            .unwrap()
            .into_iter()
            .map(|n| n.title)
            .collect();
        assert_eq!(titles, ["c", "a"], "shared and pinned, latest first");
        let s = db.memory_stats(None, None).await.unwrap();
        assert_eq!((s.notes, s.chunks, s.pinned, s.deleted), (4, 4, 2, 0));
        let shared = db.memory_stats(None, Some("all".into())).await.unwrap();
        let own = db.memory_stats(Some(1), Some("bot".into())).await.unwrap();
        assert!(shared.notes < s.notes && own.notes < s.notes);
        assert_eq!(shared.notes + own.notes, 3, "the shared and Bot 1's own");
        assert_eq!(
            db.memory_find("A", Some(1)).await.unwrap().map(|n| n.title),
            Some("a".into())
        );
        assert!(
            db.memory_find("d", Some(1)).await.unwrap().is_none(),
            "another Bot's note"
        );
    }
}
