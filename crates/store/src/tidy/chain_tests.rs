//! Tests for what the upkeep does to the prompts' chain and to the file's empty pages.
use rusqlite::params;
use serde_json::json;

use super::*;

const NOW: i64 = 100 * DAY_MS;

fn db(name: &str) -> Db {
    let dir = crate::test_support::temp_dir(&format!("tidy-{name}"));
    Db::open(&dir).unwrap()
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

async fn fill(db: &Db, rows: i64) {
    db.write(move |c| {
        let tx = c.transaction()?;
        for i in 0..rows {
            tx.execute(
                "INSERT INTO events (at_ms, thread_id, turn_id, kind, actor, body, v)
                 VALUES (?1, 1, ?2, 'chat.user', 'user', ?3, 1)",
                params![NOW, i, "x".repeat(4000)],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
    .await
    .unwrap();
}

async fn forget(db: &Db, rows: i64) {
    db.write(move |c| Ok(c.execute("DELETE FROM events WHERE turn_id < ?1", [rows])?))
        .await
        .unwrap();
}

// The empty pages are given back from a tenth of the file and a megabyte up (it was a quarter
// and four megabytes, which a 42 MB file never reached), and not for less.
#[tokio::test]
async fn the_empty_pages_go_back_from_a_tenth_of_the_file() {
    let db = db("reclaim-small");
    fill(&db, 2000).await;
    forget(&db, 100).await; // about 5% and 0.4 MB
    assert!(!db.tidy_events(NOW, DETAIL_CAP).await.unwrap().packed);
    forget(&db, 300).await; // about 15% and 1.2 MB
    assert!(db.tidy_events(NOW, DETAIL_CAP).await.unwrap().packed);
    let free: i64 = db
        .read(|c| Ok(c.query_row("PRAGMA freelist_count", [], |r| r.get(0))?))
        .await
        .unwrap();
    assert_eq!(free, 0);
}
