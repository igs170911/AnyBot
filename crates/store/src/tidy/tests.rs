//! Unit tests for `tidy`.
use rusqlite::params;
use serde_json::json;

use super::*;

fn db(name: &str) -> Db {
    let dir = crate::test_support::temp_dir(&format!("tidy-{name}"));
    Db::open(&dir).unwrap()
}

async fn put(db: &Db, at_ms: i64, thread: i64, turn: i64, kind: &'static str, body: String) {
    db.write(move |c| {
        c.execute(
            "INSERT INTO events (at_ms, thread_id, turn_id, kind, actor, body, v)
             VALUES (?1, ?2, ?3, ?4, 'bot', ?5, 1)",
            params![at_ms, thread, turn, kind, body],
        )?;
        Ok(())
    })
    .await
    .unwrap();
}

async fn count(db: &Db, kind: &'static str) -> i64 {
    db.read(move |c| {
        Ok(
            c.query_row("SELECT COUNT(*) FROM events WHERE kind = ?1", [kind], |r| {
                r.get(0)
            })?,
        )
    })
    .await
    .unwrap()
}

async fn bodies(db: &Db, kind: &'static str) -> Vec<String> {
    db.read(move |c| {
        let mut st = c.prepare("SELECT body FROM events WHERE kind = ?1 ORDER BY seq")?;
        let rows = st.query_map([kind], |r| crate::pack::column(r, 0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<String>>>()?)
    })
    .await
    .unwrap()
}

const NOW: i64 = 100 * DAY_MS;

#[tokio::test]
async fn the_pieces_of_a_finished_answer_go_and_an_unfinished_one_keeps_its_pieces() {
    let db = db("chunks");
    for _ in 0..3 {
        put(
            &db,
            NOW,
            1,
            1,
            "text.delta",
            json!({"text": "a"}).to_string(),
        )
        .await;
    }
    put(
        &db,
        NOW,
        1,
        1,
        "text.done",
        json!({"text": "aaa"}).to_string(),
    )
    .await;
    // a turn cut off: its words exist only as pieces
    put(
        &db,
        NOW,
        1,
        2,
        "text.delta",
        json!({"text": "b"}).to_string(),
    )
    .await;
    let got = db.tidy_events(NOW, DETAIL_CAP).await.unwrap();
    assert_eq!(got.chunks, 3);
    assert_eq!(count(&db, "text.delta").await, 1);
    assert_eq!(count(&db, "text.done").await, 1);
}

#[tokio::test]
async fn prompts_older_than_a_week_go() {
    let db = db("prompts");
    put(&db, NOW - 8 * DAY_MS, 1, 1, "step.prompt", "{}".to_owned()).await;
    put(&db, NOW - 6 * DAY_MS, 1, 2, "step.prompt", "{}".to_owned()).await;
    let got = db.tidy_events(NOW, DETAIL_CAP).await.unwrap();
    assert_eq!(got.prompts, 1);
    assert_eq!(count(&db, "step.prompt").await, 1);
}

#[tokio::test]
async fn only_old_long_results_a_summary_covers_are_shortened() {
    let db = db("results");
    let long = json!({"outcome": "ok", "text": "字".repeat(5000), "detail": {"x": 1}}).to_string();
    let old = NOW - 31 * DAY_MS;
    put(&db, old, 1, 1, "tool.finished", long.clone()).await; // seq 1: covered
    put(
        &db,
        old,
        1,
        1,
        "tool.finished",
        json!({"text": "short"}).to_string(),
    )
    .await;
    put(&db, old, 1, 2, "tool.finished", long.clone()).await; // seq 3: the summary keeps it
    put(
        &db,
        old,
        1,
        2,
        "context.summary",
        json!({"keep_from_seq": 3}).to_string(),
    )
    .await;
    put(&db, old, 2, 1, "tool.finished", long.clone()).await; // a thread never summarized
    put(&db, NOW, 1, 3, "tool.finished", long.clone()).await; // new
    let got = db.tidy_events(NOW, DETAIL_CAP).await.unwrap();
    assert_eq!(got.results, 1);
    let all = bodies(&db, "tool.finished").await;
    let first: Value = serde_json::from_str(&all[0]).unwrap();
    assert_eq!(first["text"].as_str().unwrap().chars().count(), 2000);
    assert_eq!(first["trimmed"], true);
    assert_eq!(first["outcome"], "ok");
    assert!(first.get("detail").is_none());
    assert_eq!(
        &all[1..],
        &[
            json!({"text": "short"}).to_string(),
            long.clone(),
            long.clone(),
            long
        ]
    );
    // a second run finds nothing more to do
    assert_eq!(
        db.tidy_events(NOW, DETAIL_CAP).await.unwrap(),
        Tidied::default()
    );
}

#[tokio::test]
async fn over_the_cap_the_oldest_detail_goes_whatever_its_age() {
    let db = db("cap");
    let long = json!({"text": "x".repeat(8000)}).to_string();
    put(&db, NOW, 1, 1, "step.prompt", "p".repeat(9000)).await;
    put(&db, NOW, 1, 1, "tool.finished", long.clone()).await;
    put(
        &db,
        NOW,
        1,
        1,
        "chat.user",
        json!({"text": "y".repeat(9000)}).to_string(),
    )
    .await;
    let got = db.tidy_events(NOW, 4000).await.unwrap();
    assert_eq!((got.prompts, got.results), (1, 1));
    assert_eq!(count(&db, "step.prompt").await, 0);
    assert!(bodies(&db, "tool.finished").await[0].len() < 4000);
    // what the person wrote is never touched
    assert!(bodies(&db, "chat.user").await[0].len() > 9000);
}

// However long AnyBot is used, the table holds a bounded amount per answer.
#[tokio::test]
async fn a_thousand_turns_leave_no_pieces_and_a_packed_file() {
    let db = db("bounded");
    for turn in 0..1000 {
        db.write(move |c| {
            let tx = c.transaction()?;
            for _ in 0..40 {
                tx.execute(
                    "INSERT INTO events (at_ms, thread_id, turn_id, kind, actor, body, v)
                     VALUES (?1, 1, ?2, 'text.delta', 'bot', ?3, 1)",
                    params![
                        NOW - 9 * DAY_MS,
                        turn,
                        json!({"text": "word ".repeat(40)}).to_string()
                    ],
                )?;
            }
            for kind in ["step.prompt", "text.done"] {
                tx.execute(
                    "INSERT INTO events (at_ms, thread_id, turn_id, kind, actor, body, v)
                     VALUES (?1, 1, ?2, ?3, 'bot', ?4, 1)",
                    params![
                        NOW - 9 * DAY_MS,
                        turn,
                        kind,
                        json!({"text": "p".repeat(6000)}).to_string()
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
        .unwrap();
    }
    let mut packed = false;
    for _ in 0..4 {
        packed |= db.tidy_events(NOW, DETAIL_CAP).await.unwrap().packed;
    }
    assert_eq!(count(&db, "text.delta").await, 0);
    assert_eq!(count(&db, "step.prompt").await, 0);
    assert_eq!(count(&db, "text.done").await, 1000);
    assert!(packed);
}

#[tokio::test]
async fn prompts_are_compressed_and_read_back_unchanged() {
    use crate::NewEvent;
    let db = db("squeeze");
    let now = 100 * DAY_MS;
    let long = json!({ "messages": [{ "role": "user", "text": "提示詞的內容。".repeat(600) }] })
        .to_string();
    // one written before compression existed, one written now
    put(&db, now, 1, 1, "step.prompt", long.clone()).await;
    let mut e = NewEvent::new("step.prompt", "bot", long.clone());
    e.thread_id = Some(1);
    db.append(e).await.unwrap();
    let kinds = || async {
        db.read(|c| {
            let mut st = c.prepare("SELECT typeof(body), length(body) FROM events ORDER BY seq")?;
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
        .unwrap()
    };
    let before = kinds().await;
    assert_eq!(
        (before[0].0.as_str(), before[1].0.as_str()),
        ("text", "blob")
    );
    let t = db.tidy_events(now, DETAIL_CAP).await.unwrap();
    assert_eq!(t.squeezed, 1);
    let after = kinds().await;
    assert_eq!(after[0].0, "blob");
    assert!(after[0].1 * 4 < i64::try_from(long.len()).unwrap());
    let read = db
        .thread_events_of_kind(1, "step.prompt", 0, u64::MAX)
        .await
        .unwrap();
    assert_eq!(read.len(), 2);
    assert!(read.iter().all(|e| e.data.body == long));
    // nothing left to do the next hour
    assert_eq!(
        db.tidy_events(now, DETAIL_CAP).await.unwrap(),
        Tidied::default()
    );
}

// #688: the space of what was dropped goes back to the disk in small writes, other writes go between them
#[tokio::test]
async fn the_file_shrinks_in_small_steps_while_other_writes_go_on() {
    let db = db("shrink");
    for _ in 0..30 {
        db.write(|c| {
            let tx = c.transaction()?;
            for turn in 0..100 {
                tx.execute(
                    "INSERT INTO events (at_ms, thread_id, turn_id, kind, actor, body, v)
                     VALUES (?1, 1, ?2, 'step.prompt', 'bot', ?3, 1)",
                    params![NOW - 9 * DAY_MS, turn, "p".repeat(6000)],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
        .unwrap();
    }
    let size = |db: &Db| std::fs::metadata(db.path()).map_or(0, |m| m.len());
    db.write(|c| {
        c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    })
    .await
    .unwrap();
    let full = size(&db);
    assert!(full > 16 << 20, "{full}");
    let other = {
        let db = db.clone();
        tokio::spawn(async move {
            for _ in 0..20 {
                db.append(crate::NewEvent::new(
                    "memory.changed",
                    "system",
                    "{}".to_owned(),
                ))
                .await
                .unwrap();
            }
        })
    };
    let out = db.tidy_events(NOW, DETAIL_CAP).await.unwrap();
    other.await.unwrap();
    assert!(out.packed);
    assert_eq!(count(&db, "step.prompt").await, 0);
    assert_eq!(count(&db, "memory.changed").await, 20);
    assert!(size(&db) < full / 4, "{} of {full}", size(&db));
}

// #687: a long result is kept compressed, every reader gets the text back, a search
// for words inside it finds the task, and the upkeep shortens it like a plain one
#[tokio::test]
async fn compressed_results_read_search_and_shorten_like_plain_ones() {
    use crate::{NewEvent, TaskFilter};
    let db = db("packed-results");
    let at = |kind: &str, body: Value| {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(1);
        e.thread_id = Some(1);
        e.turn_id = Some(1);
        e
    };
    db.append(at("chat.user", json!({"text": "look it up"})))
        .await
        .unwrap();
    db.append(at("turn.started", json!({}))).await.unwrap();
    let text = format!(
        "{} NEEDLE-in-the-result {}",
        "字句，".repeat(3000),
        "end ".repeat(500)
    );
    let body =
        json!({"id": "c1", "name": "read_file", "outcome": "done", "text": text, "duration_ms": 5});
    db.append(at("tool.finished", body.clone())).await.unwrap();
    let stored: String = db
        .read(|c| {
            Ok(c.query_row(
                "SELECT typeof(body) FROM events WHERE kind = 'tool.finished'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(stored, "blob");
    // readers see the text as it was written
    let got = db.thread_history(1).await.unwrap();
    let seen = got.iter().find(|e| e.data.kind == "tool.finished").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&seen.data.body).unwrap(),
        body
    );
    let found = |q: &str| {
        let f = TaskFilter {
            query: Some(q.to_owned()),
            ..TaskFilter::default()
        };
        let db = db.clone();
        async move { db.list_tasks(f, 10).await.unwrap().len() }
    };
    assert_eq!(found("NEEDLE-in-the").await, 1);
    assert_eq!(found("no such words").await, 0);
    // over the cap (counted in the bytes it takes in the file) it is shortened, from the compressed form
    let got = db.tidy_events(NOW, 100).await.unwrap();
    assert_eq!(got.results, 1);
    let all = bodies(&db, "tool.finished").await;
    let cut: Value = serde_json::from_str(&all[0]).unwrap();
    assert_eq!(cut["trimmed"], true);
    assert_eq!(cut["text"].as_str().unwrap().chars().count(), 2000);
    // and what is left of it is not found again every hour
    assert_eq!(db.tidy_events(NOW, 100).await.unwrap().results, 0);
}

// #687: results written before they were compressed are compressed by the upkeep, once
#[tokio::test]
async fn old_plain_results_are_compressed_by_the_upkeep() {
    let db = db("squeeze-results");
    let long = json!({"id": "a", "text": "word ".repeat(3000)}).to_string();
    put(&db, NOW, 1, 1, "tool.finished", long.clone()).await;
    put(
        &db,
        NOW,
        1,
        1,
        "tool.finished",
        json!({"text": "short"}).to_string(),
    )
    .await;
    let got = db.tidy_events(NOW, DETAIL_CAP).await.unwrap();
    assert_eq!(got.squeezed, 1);
    assert_eq!(db.tidy_events(NOW, DETAIL_CAP).await.unwrap().squeezed, 0);
    let bodies = db
        .read_since(0, 10)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.data.body)
        .collect::<Vec<_>>();
    assert_eq!(bodies[0], long);
}

// A body of Chinese text is three bytes a character: the upkeep measures bytes, as the writer does.
#[tokio::test]
async fn old_results_over_the_byte_size_but_under_the_character_size_are_compressed() {
    let db = db("squeeze-bytes");
    // 1,600 characters, 4,800 bytes
    let cjk = json!({"text": "測試中文".repeat(400)}).to_string();
    assert!(cjk.chars().count() < 4096 && cjk.len() >= 4096);
    put(&db, NOW, 1, 1, "tool.finished", cjk.clone()).await;
    assert_eq!(
        db.tidy_events(NOW, DETAIL_CAP).await.unwrap().squeezed,
        1,
        "packed"
    );
    let blobs: i64 = db
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM events WHERE typeof(body) = 'blob'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(blobs, 1);
    assert_eq!(bodies(&db, "tool.finished").await, vec![cjk]);
    assert_eq!(db.tidy_events(NOW, DETAIL_CAP).await.unwrap().squeezed, 0);
}

// A prompt written as what was added to an older one (a turn builds on the turn before) must
// still read whole when the older one is removed after a week.
#[tokio::test]
async fn a_prompt_built_on_a_removed_one_is_written_whole_first() {
    let db = db("prompt-chain");
    let m = |t: &str| json!({ "role": "user", "parts": [{ "type": "text", "text": t }] });
    let rows = [
        (
            NOW - 9 * DAY_MS,
            1,
            1,
            json!({ "messages": [m("a"), m("b")] }),
        ),
        (
            NOW - 9 * DAY_MS,
            1,
            2,
            json!({ "after": { "step": 1, "len": 2 }, "messages": [m("c")] }),
        ),
        (
            NOW - DAY_MS,
            2,
            1,
            json!({ "after": { "step": 2, "len": 3, "turn": 1 }, "messages": [m("d")] }),
        ),
        (
            NOW - DAY_MS,
            2,
            2,
            json!({ "after": { "step": 1, "len": 4 }, "messages": [m("e")] }),
        ),
    ];
    for (at, turn, step, body) in rows {
        db.write(move |c| {
            c.execute(
                "INSERT INTO events (at_ms, thread_id, turn_id, step, kind, actor, body, v)
                 VALUES (?1, 1, ?2, ?3, 'step.prompt', 'bot', ?4, 1)",
                params![at, turn, step, body.to_string()],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    }
    assert_eq!(db.tidy_events(NOW, DETAIL_CAP).await.unwrap().prompts, 2);
    let left: Vec<crate::PromptRow> = db
        .thread_events_of_kind(1, "step.prompt", 0, u64::MAX)
        .await
        .unwrap()
        .into_iter()
        .map(|e| crate::PromptRow {
            seq: i64::try_from(e.seq).unwrap(),
            turn: e.data.turn_id,
            step: e.data.step,
            body: e.data.body,
        })
        .collect();
    assert_eq!(left.len(), 2);
    assert_eq!(
        crate::rebuild_prompt(&left, 0).unwrap(),
        [m("a"), m("b"), m("c"), m("d")]
    );
    assert_eq!(
        crate::rebuild_prompt(&left, 1).unwrap(),
        [m("a"), m("b"), m("c"), m("d"), m("e")]
    );
}
