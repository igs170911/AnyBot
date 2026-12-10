//! Where messages start, read through the kind index, is what reading every event found.

use proptest::prelude::*;
use rusqlite::params;

use crate::Db;
use crate::test_support::temp_dir;

const BODIES: [(&str, &str); 7] = [
    ("chat.user", r#"{"text":"a"}"#),
    ("chat.imported", r#"{"text":"b"}"#),
    ("turn.started", "{}"),
    ("turn.started", r#"{"regenerates":1}"#),
    ("turn.started", "not json"),
    ("tool.finished", "{}"),
    ("text.done", r#"{"text":"c"}"#),
];

/// The query before the index was used: every event of the thread read.
async fn every_event(db: &Db, thread: i64, before: i64, limit: u32) -> Vec<u64> {
    db.read(move |c| {
        let mut st = c.prepare(
            "SELECT seq FROM events
             WHERE thread_id = ?1 AND seq < ?2
               AND (kind IN ('chat.user', 'chat.imported')
                    OR (kind = 'turn.started'
                        AND (NOT json_valid(body)
                             OR json_extract(body, '$.regenerates') IS NULL)))
             ORDER BY seq DESC LIMIT ?3",
        )?;
        let rows = st.query_map(params![thread, before, limit], |r| r.get::<_, u64>(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    })
    .await
    .unwrap()
}

#[test]
fn message_starts_are_the_same_whichever_way_they_are_read() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    proptest!(ProptestConfig::with_cases(48), |(
        events in prop::collection::vec((1i64..3, 0..BODIES.len()), 0..40),
        before in 0i64..45,
        limit in 1u32..8,
    )| {
        let db = Db::open(&temp_dir("message-starts-prop")).unwrap();
        rt.block_on(async {
            db.write(move |c| {
                for (thread, k) in events {
                    let (kind, body) = BODIES[k];
                    c.execute(
                        "INSERT INTO events (at_ms, thread_id, kind, actor, body, v)
                         VALUES (1, ?1, ?2, 'bot', ?3, 1)",
                        params![thread, kind, body],
                    )?;
                }
                Ok(())
            })
            .await
            .unwrap();
            for t in 1..3 {
                let got = db.thread_message_starts(t, before.unsigned_abs(), limit).await.unwrap();
                assert_eq!(got, every_event(&db, t, before, limit).await);
            }
        });
    });
}
