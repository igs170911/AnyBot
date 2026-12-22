//! Which Bots get a waiting skill ticked once it is installed: written by the old-data import
//! an earlier version had, read when the person installs such a skill.

use crate::Db;
use crate::error::Result;

impl Db {
    /// Remember that `bot_ids` are to get the waiting skill `pending_id` ticked on install, as the
    /// import did (tests only: nothing writes it any more).
    #[cfg(any(test, feature = "test-support"))]
    pub async fn pending_add_bots(&self, pending_id: i64, bot_ids: Vec<i64>) -> Result<()> {
        self.write(move |c| {
            for bot in bot_ids {
                c.execute(
                    "INSERT OR IGNORE INTO skill_pending_bots (pending_id, bot_id)
                     SELECT id, ?2 FROM skill_pending WHERE id = ?1",
                    [pending_id, bot],
                )?;
            }
            Ok(())
        })
        .await
    }

    /// The live Bots a waiting skill is to be ticked for.
    pub async fn pending_bots(&self, pending_id: i64) -> Result<Vec<i64>> {
        self.read(move |c| {
            let mut st = c.prepare(
                "SELECT p.bot_id FROM skill_pending_bots p JOIN bots b ON b.id = p.bot_id
                 WHERE p.pending_id = ?1 AND b.deleted_ms IS NULL ORDER BY p.bot_id",
            )?;
            Ok(st
                .query_map([pending_id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Tick `skill_id` for these Bots, keeping what they have ticked.
    pub async fn skill_tick_for_bots(&self, bot_ids: &[i64], skill_id: i64) -> Result<()> {
        let bots = bot_ids.to_vec();
        self.write(move |c| {
            for bot in bots {
                c.execute(
                    "INSERT OR IGNORE INTO skill_bots (bot_id, skill_id)
                     SELECT ?1, id FROM skills WHERE id = ?2",
                    [bot, skill_id],
                )?;
            }
            Ok(())
        })
        .await
    }
}
