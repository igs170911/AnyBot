//! Where the background memory work has read up to, and the events it reads (FR-mem-8, 26).

use rusqlite::{OptionalExtension, params};

use crate::Db;
use crate::error::Result;
use crate::events::{COLUMNS, Event, from_row};
use crate::settings::now_ms;
use crate::threads::to_seq;

impl Db {
    /// The last event number the work named `name` has taken in; 0 when it has not run.
    pub async fn memory_cursor(&self, name: &str) -> Result<u64> {
        let name = name.to_owned();
        self.read(move |c| {
            let n: Option<i64> = c
                .query_row(
                    "SELECT seq FROM memory_cursors WHERE name = ?1",
                    [&name],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(n.map_or(0, to_seq))
        })
        .await
    }

    /// Remember that the work named `name` has taken in everything up to `seq`.
    pub async fn memory_set_cursor(&self, name: &str, seq: u64) -> Result<()> {
        let name = name.to_owned();
        let seq = i64::try_from(seq).unwrap_or(i64::MAX);
        self.write(move |c| {
            c.execute(
                "INSERT INTO memory_cursors (name, seq, updated_ms) VALUES (?1, ?2, ?3)
                 ON CONFLICT (name) DO UPDATE SET seq = ?2, updated_ms = ?3",
                params![name, seq, now_ms()],
            )?;
            Ok(())
        })
        .await
    }

    /// The names of the rows that start with `prefix`.
    pub async fn memory_cursor_names(&self, prefix: &str) -> Result<Vec<String>> {
        let like = format!("{}%", prefix.replace(['%', '_'], ""));
        self.read(move |c| {
            let mut st = c.prepare("SELECT name FROM memory_cursors WHERE name LIKE ?1")?;
            let rows = st.query_map([&like], |r| r.get::<_, String>(0))?;
            Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
        })
        .await
    }

    /// The events of one Bot of the given `kinds` with `after < seq <= upto`, oldest first, at most `limit`.
    pub async fn bot_events_between(
        &self,
        bot_id: i64,
        after: u64,
        upto: u64,
        kinds: Vec<String>,
        limit: u32,
    ) -> Result<Vec<Event>> {
        let after = i64::try_from(after).unwrap_or(i64::MAX);
        let upto = i64::try_from(upto).unwrap_or(i64::MAX);
        self.read(move |c| {
            let mut stmt = c.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE bot_id = ?1 AND seq > ?2 AND seq <= ?3
                   AND kind IN (SELECT value FROM json_each(?4))
                 ORDER BY seq LIMIT ?5"
            ))?;
            let kinds = serde_json::to_string(&kinds).unwrap_or_else(|_| "[]".into());
            let rows = stmt.query_map(params![bot_id, after, upto, kinds, limit], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::temp_dir;
    use crate::{Db, NewEvent};

    fn db(name: &str) -> Db {
        Db::open(&temp_dir(name)).unwrap()
    }

    #[tokio::test]
    async fn a_cursor_starts_at_zero_and_keeps_what_was_set() {
        let db = db("mem-cursor-set");
        assert_eq!(db.memory_cursor("curate:1").await.unwrap(), 0);
        db.memory_set_cursor("curate:1", 42).await.unwrap();
        db.memory_set_cursor("curate:1", 50).await.unwrap();
        assert_eq!(db.memory_cursor("curate:1").await.unwrap(), 50);
        assert_eq!(db.memory_cursor("curate:2").await.unwrap(), 0);
        assert_eq!(
            db.memory_cursor_names("curate:").await.unwrap(),
            vec!["curate:1".to_owned()]
        );
    }

    #[tokio::test]
    async fn events_of_a_bot_are_read_by_kind_between_two_numbers() {
        let db = db("mem-cursor-events");
        let mut seqs = Vec::new();
        for (bot, kind) in [
            (1, "chat.user"),
            (2, "chat.user"),
            (1, "chat.notice"),
            (1, "chat.user"),
        ] {
            let mut e = NewEvent::new(kind, "user", r#"{"text":"x"}"#);
            e.bot_id = Some(bot);
            seqs.push(db.append(e).await.unwrap());
        }
        let kinds = vec!["chat.user".to_owned()];
        let all = db
            .bot_events_between(1, 0, u64::MAX, kinds.clone(), 10)
            .await
            .unwrap();
        assert_eq!(
            all.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![seqs[0], seqs[3]]
        );
        let later = db
            .bot_events_between(1, seqs[0], seqs[3] - 1, kinds, 10)
            .await
            .unwrap();
        assert!(later.is_empty());
    }
}
