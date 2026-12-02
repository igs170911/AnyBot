//! Unsent drafts (one per thread) and the thread each device looked at last.

use rusqlite::{OptionalExtension, params};

use super::{THREAD_COLUMNS, Thread, thread_row};
use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

impl Db {
    /// The thread's draft; empty if there is none.
    pub async fn get_draft(&self, thread_id: i64) -> Result<String> {
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT text FROM drafts WHERE thread_id = ?1",
                    [thread_id],
                    |r| r.get(0),
                )
                .optional()?
                .unwrap_or_default())
        })
        .await
    }

    /// Keep `text` as the thread's draft; an empty text deletes it.
    pub async fn set_draft(&self, thread_id: i64, text: &str) -> Result<()> {
        let text = text.to_owned();
        self.write(move |conn| {
            if text.is_empty() {
                conn.execute("DELETE FROM drafts WHERE thread_id = ?1", [thread_id])?;
            } else {
                conn.execute(
                    "INSERT INTO drafts (thread_id, text, updated_ms) VALUES (?1, ?2, ?3)
                     ON CONFLICT (thread_id)
                     DO UPDATE SET text = excluded.text, updated_ms = excluded.updated_ms",
                    params![thread_id, text, now_ms()],
                )?;
            }
            Ok(())
        })
        .await
    }

    /// Remember that `device` is looking at `thread_id` of its Bot.
    pub async fn set_last_thread(&self, device: &str, thread_id: i64) -> Result<()> {
        let device = device.to_owned();
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO device_last_thread (device_id, bot_id, thread_id)
                 SELECT ?1, bot_id, id FROM threads WHERE id = ?2 AND deleted_ms IS NULL
                 ON CONFLICT (device_id, bot_id)
                 DO UPDATE SET thread_id = excluded.thread_id",
                params![device, thread_id],
            )?;
            Ok(())
        })
        .await
    }

    /// The thread `device` looked at last for the Bot, if it still exists.
    pub async fn last_thread(&self, device: &str, bot_id: i64) -> Result<Option<Thread>> {
        let device = device.to_owned();
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    &format!(
                        "SELECT {THREAD_COLUMNS} FROM threads WHERE deleted_ms IS NULL AND id =
                         (SELECT thread_id FROM device_last_thread
                          WHERE device_id = ?1 AND bot_id = ?2)"
                    ),
                    params![device, bot_id],
                    thread_row,
                )
                .optional()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::temp_dir;
    use crate::{Db, NewBot};

    async fn bot(db: &Db) -> i64 {
        db.create_bot(NewBot {
            name: "甲".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("甲"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap()
        .id
    }

    #[tokio::test]
    async fn draft_roundtrip_and_clear() {
        let db = Db::open(&temp_dir("draft-rt")).unwrap();
        let b = bot(&db).await;
        let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
        assert_eq!(db.get_draft(t).await.unwrap(), "");
        db.set_draft(t, "寫到一半").await.unwrap();
        db.set_draft(t, "寫到一半的字").await.unwrap();
        assert_eq!(db.get_draft(t).await.unwrap(), "寫到一半的字");
        db.set_draft(t, "").await.unwrap();
        assert_eq!(db.get_draft(t).await.unwrap(), "");
    }

    // FR-thr-2
    #[tokio::test]
    async fn last_thread_is_per_device_and_skips_deleted() {
        let db = Db::open(&temp_dir("draft-last")).unwrap();
        let b = bot(&db).await;
        let t1 = db.thread_for_bot(b).await.unwrap().unwrap().id;
        let t2 = db.create_thread(b).await.unwrap().unwrap().id;
        assert!(db.last_thread("d1", b).await.unwrap().is_none());
        db.set_last_thread("d1", t1).await.unwrap();
        db.set_last_thread("d2", t2).await.unwrap();
        assert_eq!(db.last_thread("d1", b).await.unwrap().unwrap().id, t1);
        assert_eq!(db.last_thread("d2", b).await.unwrap().unwrap().id, t2);
        db.delete_thread(t1).await.unwrap();
        assert!(db.last_thread("d1", b).await.unwrap().is_none());
    }
}
