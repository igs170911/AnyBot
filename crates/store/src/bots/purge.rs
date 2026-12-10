//! Deleted Bots stay in "recently deleted" for [`KEEP_DELETED_DAYS`] days, then go for good
//! (FR-bot-11). Their activity events stay: the event table has no link to the Bot rows.

use rusqlite::Connection;

use crate::Db;
use crate::error::Result;

/// How long a deleted Bot can still be restored.
pub const KEEP_DELETED_DAYS: i64 = 30;
const DAY_MS: i64 = 24 * 3600 * 1000;

/// Tables that name a Bot without a foreign key (the ones with one go by `ON DELETE CASCADE`).
const LOOSE: [&str; 6] = [
    "skill_bots",
    "bot_browser_profiles",
    "mcp_bots",
    "command_groups",
    "gate_rules",
    "device_last_thread",
];

/// Remove every Bot deleted before `before_ms` and what only it owned.
fn purge(conn: &mut Connection, before_ms: i64) -> Result<usize> {
    let ids: Vec<i64> = {
        let mut st =
            conn.prepare("SELECT id FROM bots WHERE deleted_ms IS NOT NULL AND deleted_ms < ?1")?;
        st.query_map([before_ms], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let tx = conn.transaction()?;
    for id in &ids {
        for table in LOOSE {
            tx.execute(&format!("DELETE FROM {table} WHERE bot_id = ?1"), [id])?;
        }
        tx.execute(
            "DELETE FROM settings WHERE scope = 'bot' AND owner = ?1",
            [id.to_string()],
        )?;
        tx.execute("DELETE FROM bots WHERE id = ?1", [id])?;
    }
    tx.commit()?;
    Ok(ids.len())
}

impl Db {
    /// Remove for good the Bots deleted more than [`KEEP_DELETED_DAYS`] days before `now_ms`.
    /// Returns how many went.
    pub async fn purge_deleted_bots(&self, now_ms: i64) -> Result<usize> {
        let before = now_ms - KEEP_DELETED_DAYS * DAY_MS;
        self.write(move |c| purge(c, before)).await
    }
}

#[cfg(test)]
#[path = "purge_tests.rs"]
mod tests;
