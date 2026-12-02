//! The process groups of running commands (NFR-files-5), so the ones a crash
//! left behind can be ended when AnyBot starts again.

use rusqlite::params;

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

impl Db {
    /// Note a command's process group `pgid`, whose first process has start mark `mark`.
    pub async fn command_started(&self, pgid: i64, mark: String, bot_id: i64) -> Result<()> {
        self.write(move |c| {
            c.execute(
                "INSERT OR REPLACE INTO command_groups (pgid, mark, bot_id, started_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                params![pgid, mark, bot_id, now_ms()],
            )?;
            Ok(())
        })
        .await
    }

    /// The group `pgid` has ended.
    pub async fn command_ended(&self, pgid: i64) -> Result<()> {
        self.write(move |c| {
            c.execute("DELETE FROM command_groups WHERE pgid = ?1", [pgid])?;
            Ok(())
        })
        .await
    }

    /// Every group still listed, with its mark, and the list emptied: what the
    /// last run left behind.
    pub async fn take_command_groups(&self) -> Result<Vec<(i64, String)>> {
        self.write(|c| {
            let tx = c.transaction()?;
            let rows = {
                let mut st = tx.prepare("SELECT pgid, mark FROM command_groups ORDER BY pgid")?;
                st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<Vec<(i64, String)>>>()?
            };
            tx.execute("DELETE FROM command_groups", [])?;
            tx.commit()?;
            Ok(rows)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::Db;
    use crate::test_support::temp_dir;

    #[tokio::test]
    async fn groups_are_listed_until_they_end_and_taken_once() {
        let db = Db::open(&temp_dir("command-groups")).unwrap();
        db.command_started(10, "a".into(), 1).await.unwrap();
        db.command_started(11, "b".into(), 1).await.unwrap();
        db.command_started(12, "c".into(), 2).await.unwrap();
        db.command_ended(11).await.unwrap();
        let left = db.take_command_groups().await.unwrap();
        assert_eq!(left, [(10, "a".to_owned()), (12, "c".to_owned())]);
        assert!(db.take_command_groups().await.unwrap().is_empty());
    }
}
