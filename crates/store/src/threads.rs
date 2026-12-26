//! Threads (one conversation of a Bot) and reading their events back.

#[cfg(test)]
mod bug_props_tests;
mod calls;
mod drafts;
mod follow;
mod gist;
mod list;
mod log;
#[cfg(test)]
mod log_tests;
mod manage;
mod now;
mod open;
mod project;
mod search;
#[cfg(test)]
mod starts_tests;
mod state;
#[cfg(test)]
mod tests;
mod todo;

pub use calls::LastCall;
pub use follow::Follow;
pub use list::{BotActivity, ThreadRow};
pub(crate) use log::Logs;
pub use log::ThreadLog;
pub use now::NowThread;
pub(crate) use search::like_pattern;
pub use search::{SearchHit, TitleHit};
pub use state::{BotState, ThreadNeed};
pub use todo::TodoThread;

use rusqlite::{OptionalExtension, Row, params};

use crate::error::Result;
use crate::events::{COLUMNS, from_row};
use crate::settings::now_ms;
use crate::{Db, Event};

/// Where a forked thread's history comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForkLink {
    /// The thread it was forked from.
    pub thread_id: i64,
    /// Messages up to and including this seq were copied over.
    pub seq: u64,
}

/// A conversation of one Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    /// Row id.
    pub id: i64,
    /// The Bot it belongs to.
    pub bot_id: i64,
    /// Title made by the model; empty until it has one.
    pub title_auto: String,
    /// Title given by the user; wins over the automatic one.
    pub title_custom: Option<String>,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_ms: i64,
    /// Last activity, milliseconds since the Unix epoch.
    pub updated_ms: i64,
    /// When it was archived, if it was.
    pub archived_ms: Option<i64>,
    /// When it was deleted, if it was. Its events stay.
    pub deleted_ms: Option<i64>,
    /// The thread it was forked from, if any.
    pub forked_from: Option<ForkLink>,
    /// The project folder it works in; `None`: the Bot's own work folder.
    pub project_dir: Option<String>,
}

impl Thread {
    /// The title to show: the user's, else the automatic one; empty if none.
    pub fn title(&self) -> &str {
        self.title_custom
            .as_deref()
            .filter(|t| !t.is_empty())
            .unwrap_or(&self.title_auto)
    }
}

pub(crate) const THREAD_COLUMNS: &str = "id, bot_id, title_auto, title_custom, created_ms, updated_ms, archived_ms, deleted_ms, forked_from_thread, forked_from_seq, project_dir";

pub(crate) fn thread_row(r: &Row<'_>) -> rusqlite::Result<Thread> {
    let from: Option<i64> = r.get(8)?;
    let seq: Option<i64> = r.get(9)?;
    Ok(Thread {
        id: r.get(0)?,
        bot_id: r.get(1)?,
        title_auto: r.get(2)?,
        title_custom: r.get(3)?,
        created_ms: r.get(4)?,
        updated_ms: r.get(5)?,
        archived_ms: r.get(6)?,
        deleted_ms: r.get(7)?,
        forked_from: from.map(|thread_id| ForkLink {
            thread_id,
            seq: to_seq(seq.unwrap_or(0)),
        }),
        project_dir: r.get(10)?,
    })
}

pub(crate) fn to_seq(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// A seq as SQLite stores it; too-large values mean "no limit".
fn from_seq(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl Db {
    /// The Bot's most recent thread that is neither archived nor deleted,
    /// created if there is none. `None` if there is no such Bot.
    pub async fn thread_for_bot(&self, bot_id: i64) -> Result<Option<Thread>> {
        self.write(move |conn| {
            let sql = format!(
                "SELECT {THREAD_COLUMNS} FROM threads
                 WHERE bot_id = ?1 AND archived_ms IS NULL AND deleted_ms IS NULL
                 ORDER BY EXISTS(SELECT 1 FROM drafts d WHERE d.thread_id = threads.id)
                     AND NOT EXISTS(SELECT 1 FROM tasks k WHERE k.thread_id = threads.id),
                   updated_ms DESC, id DESC LIMIT 1"
            );
            if let Some(t) = conn.query_row(&sql, [bot_id], thread_row).optional()? {
                return Ok(Some(t));
            }
            manage::insert_thread(conn, bot_id)
        })
        .await
    }

    /// One thread.
    pub async fn get_thread(&self, id: i64) -> Result<Option<Thread>> {
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    &format!("SELECT {THREAD_COLUMNS} FROM threads WHERE id = ?1"),
                    [id],
                    thread_row,
                )
                .optional()?)
        })
        .await
    }

    /// Record activity on a thread.
    pub async fn touch_thread(&self, id: i64) -> Result<()> {
        self.write(move |conn| {
            conn.execute(
                "UPDATE threads SET updated_ms = ?1 WHERE id = ?2",
                params![now_ms(), id],
            )?;
            Ok(())
        })
        .await
    }

    /// Events of a thread without the text deltas, with `seq < before`,
    /// newest first, at most `limit`.
    pub async fn thread_page(&self, thread_id: i64, before: u64, limit: u32) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND seq < ?2 AND kind NOT IN ('text.delta', 'step.prompt')
                 ORDER BY seq DESC LIMIT ?3"
            ))?;
            let rows = stmt.query_map(params![thread_id, from_seq(before), limit], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Seqs where messages of a thread start (a message of the person, or an
    /// answer that is not a regeneration of an earlier one), with
    /// `seq < before`, newest first, at most `limit`.
    pub async fn thread_message_starts(
        &self,
        thread_id: i64,
        before: u64,
        limit: u32,
    ) -> Result<Vec<u64>> {
        self.read(move |conn| {
            // one walk of the (thread, kind, seq) index per kind, newest first, not one of every event
            let mut stmt = conn.prepare_cached(
                "SELECT seq FROM (
                   SELECT seq FROM (SELECT seq FROM events
                     WHERE thread_id = ?1 AND kind = 'chat.user' AND seq < ?2
                     ORDER BY seq DESC LIMIT ?3)
                   UNION ALL
                   SELECT seq FROM (SELECT seq FROM events
                     WHERE thread_id = ?1 AND kind = 'chat.imported' AND seq < ?2
                     ORDER BY seq DESC LIMIT ?3)
                   UNION ALL
                   SELECT seq FROM (SELECT seq FROM events
                     WHERE thread_id = ?1 AND kind = 'turn.started' AND seq < ?2
                       AND (NOT json_valid(body) OR json_extract(body, '$.regenerates') IS NULL)
                     ORDER BY seq DESC LIMIT ?3))
                 ORDER BY seq DESC LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![thread_id, from_seq(before), limit], |r| {
                r.get::<_, i64>(0)
            })?;
            let seqs = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(seqs.into_iter().map(to_seq).collect())
        })
        .await
    }

    /// Events of a thread without the text deltas, `from <= seq < before`,
    /// oldest first.
    pub async fn thread_range(&self, thread_id: i64, from: u64, before: u64) -> Result<Vec<Event>> {
        let log = self.thread_log(thread_id).await?;
        Ok(log::range(&log.events, from, before).to_vec())
    }

    /// Events of one `kind` of a thread, `from <= seq <= upto`, oldest first.
    pub async fn thread_events_of_kind(
        &self,
        thread_id: i64,
        kind: &str,
        from: u64,
        upto: u64,
    ) -> Result<Vec<Event>> {
        let kind = kind.to_owned();
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND kind = ?2 AND seq >= ?3 AND seq <= ?4
                 ORDER BY seq"
            ))?;
            let rows = stmt.query_map(
                params![thread_id, kind, from_seq(from), from_seq(upto)],
                from_row,
            )?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// All events of a thread without the text deltas, oldest first.
    pub async fn thread_history(&self, thread_id: i64) -> Result<Vec<Event>> {
        Ok(self.thread_log(thread_id).await?.events.to_vec())
    }

    /// Like [`Db::thread_history`], only events with `seq <= upto`.
    pub async fn thread_history_upto(&self, thread_id: i64, upto: u64) -> Result<Vec<Event>> {
        let log = self.thread_log(thread_id).await?;
        Ok(log::range(&log.events, 0, upto.saturating_add(1)).to_vec())
    }

    /// What the user said last in a thread (a message of theirs, an interjection too).
    pub async fn last_user_text(&self, thread_id: i64) -> Result<Option<String>> {
        let body = self.last_user_body(thread_id).await?;
        Ok(body.and_then(|v| v["text"].as_str().map(str::to_owned)))
    }

    /// The last message to the Bot in a thread, whole.
    pub async fn last_user_body(&self, thread_id: i64) -> Result<Option<serde_json::Value>> {
        self.read(move |conn| {
            let body: Option<String> = conn
                .query_row(
                    "SELECT body FROM events WHERE thread_id = ?1 AND kind = 'chat.user'
                     ORDER BY seq DESC LIMIT 1",
                    params![thread_id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(body.and_then(|b| serde_json::from_str(&b).ok()))
        })
        .await
    }

    /// The seq of the last message the user wrote in a thread.
    pub async fn last_user_seq(&self, thread_id: i64) -> Result<Option<u64>> {
        self.read(move |conn| {
            let seq: Option<i64> = conn
                .query_row(
                    "SELECT seq FROM events WHERE thread_id = ?1 AND kind = 'chat.user'
                     ORDER BY seq DESC LIMIT 1",
                    params![thread_id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(seq.and_then(|s| u64::try_from(s).ok()))
        })
        .await
    }

    /// The interjection events of a thread, oldest first.
    pub async fn thread_interjections(&self, thread_id: i64) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND kind >= 'interject.' AND kind < 'interject/'
                 ORDER BY seq"
            ))?;
            let rows = stmt.query_map([thread_id], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The text deltas of one turn with `seq <= upto`, oldest first.
    pub async fn turn_deltas(&self, thread_id: i64, turn_id: i64, upto: u64) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND turn_id = ?2 AND kind = 'text.delta' AND seq <= ?3
                 ORDER BY seq"
            ))?;
            let rows = stmt.query_map(params![thread_id, turn_id, from_seq(upto)], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The tool calls and their results of one turn, oldest first: what the check of the answer reads (INV-rule-2).
    pub async fn turn_tool_events(&self, thread_id: i64, turn_id: i64) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND turn_id = ?2 AND kind IN ('tool.call', 'tool.finished')
                 ORDER BY seq"
            ))?;
            let rows = stmt.query_map(params![thread_id, turn_id], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Where a thread's prompt starts: what its newest summary keeps, and the person's
    /// last message when that is older. 0 when the thread was never summarized, so
    /// reading for the prompt costs what the model can hold, not what was ever said.
    pub async fn prompt_floor(&self, thread_id: i64) -> Result<u64> {
        self.read(move |conn| {
            let last = |kind: &str, what: &str| -> Result<Option<i64>> {
                Ok(conn
                    .query_row(
                        &format!(
                            "SELECT {what} FROM events WHERE thread_id = ?1 AND kind = ?2
                             ORDER BY seq DESC LIMIT 1"
                        ),
                        params![thread_id, kind],
                        |r| r.get::<_, Option<i64>>(0),
                    )
                    .optional()?
                    .flatten())
            };
            let Some(keep) = last("context.summary", "json_extract(body, '$.keep_from_seq')")?
            else {
                return Ok(0);
            };
            let said = last("chat.user", "seq")?.unwrap_or(keep);
            Ok(to_seq(keep.min(said).max(0)))
        })
        .await
    }

    /// Seq of the newest event of a thread; 0 if it has none.
    pub async fn thread_last_seq(&self, thread_id: i64) -> Result<u64> {
        self.read(move |conn| {
            let n: i64 = conn.query_row(
                "SELECT COALESCE(MAX(seq), 0) FROM events WHERE thread_id = ?1",
                [thread_id],
                |r| r.get(0),
            )?;
            Ok(to_seq(n))
        })
        .await
    }

    /// The id the next turn of the thread should use.
    pub async fn next_turn_id(&self, thread_id: i64) -> Result<i64> {
        self.read(move |conn| {
            Ok(conn.query_row(
                "SELECT COALESCE(MAX(turn_id), 0) + 1 FROM events WHERE thread_id = ?1",
                [thread_id],
                |r| r.get(0),
            )?)
        })
        .await
    }
}
