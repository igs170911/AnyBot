//! What the program left open when it stopped: turns with no end, for going on with them after a restart, and
//! background commands nobody saw end.

use std::collections::HashSet;

use rusqlite::params;
use serde_json::{Value, json};

use crate::error::Result;
use crate::events::{COLUMNS, from_row};
use crate::{Db, Event, NewEvent};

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

    /// The `job.started` events before `before_ms` whose command has no `job.ended`, oldest first.
    pub async fn unended_jobs(&self, before_ms: i64) -> Result<Vec<Event>> {
        let all = self
            .read(|conn| {
                let mut stmt = conn.prepare(&format!(
                    "SELECT {COLUMNS} FROM events WHERE kind IN ('job.started', 'job.ended') ORDER BY seq"
                ))?;
                let rows = stmt.query_map([], from_row)?;
                Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
            })
            .await?;
        let ended: HashSet<u64> = all
            .iter()
            .filter(|e| e.data.kind == "job.ended")
            .filter_map(|e| serde_json::from_str::<Value>(&e.data.body).ok())
            .filter_map(|b| b.get("started_seq")?.as_u64())
            .collect();
        Ok(all
            .into_iter()
            .filter(|e| e.data.kind == "job.started" && e.at_ms < before_ms)
            .filter(|e| !ended.contains(&e.seq))
            .collect())
    }

    /// Close in the log the command that `started` began and that ended with the program that ran it. The seq of
    /// its `job.ended`.
    pub async fn end_lost_job(&self, started: &Event) -> Result<u64> {
        let b: Value = serde_json::from_str(&started.data.body).unwrap_or(Value::Null);
        let end = json!({
            "id": b["id"].as_u64().unwrap_or(0),
            "command": b["command"].as_str().unwrap_or_default(),
            "exit": -1,
            "secs": 0,
            "by": "restart",
            "started_seq": started.seq,
        });
        let mut e = NewEvent::new("job.ended", "bot", end.to_string());
        e.bot_id = started.data.bot_id;
        e.thread_id = started.data.thread_id;
        self.append(e).await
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

    #[tokio::test]
    async fn a_command_with_no_end_is_unended_until_one_names_it() {
        let db = Db::open(&temp_dir("open-jobs")).unwrap();
        ev(&db, 1, "job.started").await;
        ev(&db, 2, "job.started").await;
        let seqs = |all: Vec<crate::Event>| all.iter().map(|e| e.seq).collect::<Vec<_>>();
        let open = seqs(db.unended_jobs(i64::MAX).await.unwrap());
        assert_eq!(open.len(), 2);
        assert!(db.unended_jobs(0).await.unwrap().is_empty());
        let body = format!("{{\"started_seq\":{}}}", open[0]);
        let mut e = NewEvent::new("job.ended", "bot", body);
        e.thread_id = Some(1);
        db.append(e).await.unwrap();
        let left = db.unended_jobs(i64::MAX).await.unwrap();
        assert_eq!(seqs(left.clone()), open[1..]);
        db.end_lost_job(&left[0]).await.unwrap();
        assert!(db.unended_jobs(i64::MAX).await.unwrap().is_empty());
    }
}
