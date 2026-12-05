//! The conversations whose last turn never ended (the program stopped while it ran), for going on with them after a restart.

use rusqlite::params;

use crate::Db;
use crate::error::Result;

impl Db {
    /// The conversations whose newest turn began at `since_ms` or later and has no end.
    pub async fn open_turn_threads(&self, since_ms: i64) -> Result<Vec<i64>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT s.thread_id FROM (
                   SELECT thread_id, MAX(seq) AS seq, MAX(at_ms) AS at_ms FROM events
                   WHERE kind = 'turn.started' AND thread_id IS NOT NULL GROUP BY thread_id
                 ) s
                 WHERE s.at_ms >= ?1 AND NOT EXISTS (
                   SELECT 1 FROM events e
                   WHERE e.thread_id = s.thread_id AND e.kind = 'turn.ended' AND e.seq > s.seq
                 )
                 ORDER BY s.seq",
            )?;
            let rows = stmt.query_map(params![since_ms], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<i64>>>()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::temp_dir;
    use crate::{Db, NewEvent};

    async fn ev(db: &Db, thread: i64, kind: &str) {
        let mut e = NewEvent::new(kind, "bot", "{}".to_owned());
        e.thread_id = Some(thread);
        db.append(e).await.unwrap();
    }

    // FR-loop-17
    #[tokio::test]
    async fn only_a_conversation_whose_last_turn_has_no_end_is_open() {
        let db = Db::open(&temp_dir("open-turns")).unwrap();
        ev(&db, 1, "turn.started").await;
        ev(&db, 1, "turn.ended").await;
        ev(&db, 2, "turn.started").await;
        ev(&db, 3, "turn.started").await;
        ev(&db, 3, "turn.ended").await;
        ev(&db, 3, "turn.started").await;
        assert_eq!(db.open_turn_threads(0).await.unwrap(), [2, 3]);
        assert!(db.open_turn_threads(i64::MAX).await.unwrap().is_empty());
    }
}
