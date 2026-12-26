//! Conversations that work in a project folder (「寫程式」): making one, and
//! listing them. A project is nothing of its own, only the folder its
//! conversations name.

#[cfg(test)]
mod tests;

use rusqlite::{OptionalExtension, params};

use super::Thread;
use super::list::{ThreadRow, listed_row, thread_cols};
use super::manage::{insert_thread, load};
use super::state::{failed_sql, unread_sql};
use crate::Db;
use crate::error::Result;

impl Db {
    /// A new, empty thread for the Bot that works in the folder `dir` (a real,
    /// absolute path). `None` if there is no such Bot.
    pub async fn create_project_thread(&self, bot_id: i64, dir: String) -> Result<Option<Thread>> {
        self.write(move |conn| {
            let Some(t) = insert_thread(conn, bot_id)? else {
                return Ok(None);
            };
            conn.execute(
                "UPDATE threads SET project_dir = ?1 WHERE id = ?2",
                params![dir, t.id],
            )?;
            load(conn, t.id)
        })
        .await
    }

    /// The thread works in the folder `dir` from now on.
    pub async fn set_thread_project(&self, id: i64, dir: String) -> Result<()> {
        self.write(move |conn| {
            let set = "UPDATE threads SET project_dir = ?1 WHERE id = ?2";
            conn.execute(set, params![dir, id])?;
            Ok(())
        })
        .await
    }

    /// The project folder of a thread; `None` when it has none.
    pub async fn thread_project(&self, id: i64) -> Result<Option<String>> {
        self.read(move |conn| {
            Ok(conn
                .prepare_cached("SELECT project_dir FROM threads WHERE id = ?1")?
                .query_row([id], |r| r.get(0))
                .optional()?
                .flatten())
        })
        .await
    }

    /// The command that runs in the project `dir` whenever a Bot says it is done changing it.
    pub async fn project_check(&self, dir: String) -> Result<Option<String>> {
        self.read(move |conn| {
            Ok(conn
                .prepare_cached("SELECT command FROM project_checks WHERE dir = ?1")?
                .query_row([dir], |r| r.get(0))
                .optional()?)
        })
        .await
    }

    /// Set the command of [`Self::project_check`]; an empty one takes it away.
    pub async fn set_project_check(&self, dir: String, command: String) -> Result<()> {
        self.write(move |conn| {
            if command.is_empty() {
                conn.execute("DELETE FROM project_checks WHERE dir = ?1", [dir])?;
            } else {
                let put = "INSERT INTO project_checks (dir, command) VALUES (?1, ?2)
                           ON CONFLICT (dir) DO UPDATE SET command = excluded.command";
                conn.execute(put, [dir, command])?;
            }
            Ok(())
        })
        .await
    }

    /// Every project folder the Bot has a conversation in that is not deleted.
    pub async fn bot_projects(&self, bot_id: i64) -> Result<Vec<String>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT DISTINCT project_dir FROM threads
                 WHERE bot_id = ?1 AND project_dir IS NOT NULL AND deleted_ms IS NULL
                 ORDER BY project_dir",
            )?;
            let rows = stmt.query_map([bot_id], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Project folders no conversation is left in, the last one deleted (or its Bot) before `ms`.
    pub async fn left_projects(&self, ms: i64) -> Result<Vec<String>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT t.project_dir FROM threads t LEFT JOIN bots b ON b.id = t.bot_id
                 WHERE t.project_dir IS NOT NULL GROUP BY t.project_dir
                 HAVING max(coalesce(t.deleted_ms, b.deleted_ms, 9223372036854775807)) < ?1",
            )?;
            let rows = stmt.query_map([ms], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The newest conversations that work in a project, of every Bot, most
    /// recent first; not the archived ones nor those of a deleted Bot.
    pub async fn project_threads(&self, limit: u32, device: &str) -> Result<Vec<ThreadRow>> {
        let device = device.to_owned();
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {}, {}, {}
                 FROM threads t JOIN bots b ON b.id = t.bot_id
                 WHERE t.project_dir IS NOT NULL AND t.deleted_ms IS NULL
                   AND t.archived_ms IS NULL AND b.deleted_ms IS NULL
                 ORDER BY t.updated_ms DESC, t.id DESC LIMIT ?2",
                thread_cols(),
                unread_sql(),
                failed_sql(),
            ))?;
            let rows = stmt.query_map(params![device, limit], listed_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}
