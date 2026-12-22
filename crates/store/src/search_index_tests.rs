//! Backups leave the activity search's index out; a restore builds it again and finds the same.

use rusqlite::Connection;
use serde_json::json;

use super::has_index;
use crate::test_support::temp_dir;
use crate::{Db, NewEvent, TaskFilter};
use crate::{export_portable, finish_restore, stage_restore};

async fn ev(db: &Db, kind: &str, body: serde_json::Value) {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(1);
    e.thread_id = Some(10);
    e.turn_id = Some(1);
    db.append(e).await.unwrap();
}

async fn found(db: &Db, q: &str) -> Vec<i64> {
    let f = TaskFilter {
        query: Some(q.to_owned()),
        ..TaskFilter::default()
    };
    db.list_tasks(f, 100)
        .await
        .unwrap()
        .iter()
        .map(|r| r.id)
        .collect()
}

// INV-event-10: a backup has no activity search index, and the database restored from it finds
// the same tasks as before (bodies kept as text and kept compressed alike).
#[tokio::test]
async fn a_backup_leaves_the_index_out_and_a_restore_builds_it_again() {
    let dir = temp_dir("search-index-backup");
    let db = Db::open(&dir).unwrap();
    ev(&db, "chat.user", json!({ "text": "start" })).await;
    ev(&db, "turn.started", json!({})).await;
    let call =
        json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": "plainword" } });
    ev(&db, "tool.call", call).await;
    let pad = "y".repeat(2100);
    let result = json!({ "id": "a", "name": "shell", "outcome": "done",
        "text": format!("{pad}packedword{pad}") });
    ev(&db, "tool.finished", result).await;
    let packed: i64 = db
        .read(|c| {
            Ok(c.query_row(
                "SELECT count(*) FROM events WHERE typeof(body) = 'blob'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(packed, 1, "the long result is kept compressed");
    let before = (
        found(&db, "plainword").await,
        found(&db, "packedword").await,
    );
    assert_eq!(before.0.len(), 1);
    assert_eq!(before.1.len(), 1);

    let made = db
        .backup_into(&dir.join("backups"), "b.db.zst")
        .await
        .unwrap();
    let plain = dir.join("plain.db");
    export_portable(&made.info.path, &plain).unwrap();
    assert!(!has_index(&Connection::open(&plain).unwrap()).unwrap());
    // the database being backed up keeps its index
    assert_eq!(found(&db, "packedword").await, before.1);

    drop(db);
    stage_restore(&dir, &made.info.path, None).unwrap();
    assert!(finish_restore(&dir).unwrap());
    let db = Db::open(&dir).unwrap();
    assert_eq!(found(&db, "plainword").await, before.0);
    assert_eq!(found(&db, "packedword").await, before.1);
    assert!(found(&db, "absentword").await.is_empty());
    // the triggers came back too: what is written after the restore is found
    let call =
        json!({ "id": "b", "name": "shell", "kind": "run", "args": { "command": "laterword" } });
    ev(&db, "tool.call", call).await;
    assert_eq!(found(&db, "laterword").await, before.0);
    change_first_call(&db, "changedword").await;
    assert_eq!(found(&db, "changedword").await, before.0);
}

async fn change_first_call(db: &Db, word: &str) {
    let body = json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": word } });
    let body = body.to_string();
    db.write(move |c| {
        Ok(c.execute(
            "UPDATE events SET body = ?1 WHERE seq = (SELECT MIN(seq) FROM events WHERE kind = 'tool.call')",
            [body],
        )?)
    })
    .await
    .unwrap();
}

// INV-event-8: a body changed after it was written is found by its new text. Before 0079 the
// two triggers of a change ran newest first and the event fell out of the index; 0079 joins them
// and puts back the events of the threads already changed.
#[tokio::test]
async fn a_changed_body_is_found_and_0079_repairs_what_was_lost() {
    let dir = temp_dir("search-index-0079");
    let idx = crate::MIGRATIONS
        .iter()
        .position(|m| m.name == "0078_unpacked_index")
        .expect("0078_unpacked_index migration present");
    let before_fix = &crate::MIGRATIONS[..=idx];
    assert_eq!(
        before_fix.last().map(|m| m.name),
        Some("0078_unpacked_index")
    );
    let db = Db::open_with(&dir, before_fix).unwrap();
    ev(&db, "chat.user", json!({ "text": "start" })).await;
    ev(&db, "turn.started", json!({})).await;
    let call =
        json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": "oldword" } });
    ev(&db, "tool.call", call).await;
    // the index itself: the task list asks for columns this old database does not have yet
    let old = db.read(|c| Ok(indexed(c, "oldword"))).await.unwrap();
    assert_eq!(old, 1);
    change_first_call(&db, "newword").await;
    let new = db.read(|c| Ok(indexed(c, "newword"))).await.unwrap();
    assert_eq!(new, 0, "lost with the triggers of 0075");
    drop(db);

    let db = Db::open(&dir).unwrap();
    let task = found(&db, "newword").await;
    assert_eq!(task.len(), 1, "0079 puts it back");
    assert!(found(&db, "oldword").await.is_empty());
    change_first_call(&db, "thirdword").await;
    assert_eq!(found(&db, "thirdword").await, task);
    assert!(found(&db, "newword").await.is_empty());
}

fn indexed(c: &Connection, word: &str) -> i64 {
    c.query_row(
        "SELECT count(*) FROM event_search WHERE event_search MATCH ?1",
        [format!("\"{}\"", &word[..3])],
        |r| r.get(0),
    )
    .unwrap()
}

// INV-event-8: the search finds what a person typed, what the Bot answered and what a tool was
// asked and gave back; the records without words (decisions, usage numbers, markers) are not
// in the index, and 0082 takes the entries it had of them out.
#[tokio::test]
async fn records_without_words_are_not_searched_and_0082_clears_the_old_entries() {
    let dir = temp_dir("search-index-lean");
    let db = Db::open(&dir).unwrap();
    ev(&db, "chat.user", json!({ "text": "wuser question" })).await;
    ev(&db, "turn.started", json!({})).await;
    ev(
        &db,
        "text.done",
        json!({ "text": "wanswer given", "interrupted": false }),
    )
    .await;
    let call = json!({ "id": "a", "name": "shell", "args": { "command": "wargs" } });
    ev(&db, "tool.call", call).await;
    ev(
        &db,
        "tool.finished",
        json!({ "id": "a", "text": "wresult" }),
    )
    .await;
    ev(
        &db,
        "gate.decided",
        json!({ "id": "a", "why": "wgate", "result": "allow" }),
    )
    .await;
    ev(&db, "model.call", json!({ "error_message": "wmodel" })).await;
    ev(&db, "tool.started", json!({ "id": "wstart" })).await;
    // a kind this version no longer writes; old databases still hold it
    let mut old = NewEvent::new("presentation.decided", "bot", r#"{"reason":"wpres"}"#);
    old.thread_id = Some(10);
    db.append_retired(old).await.unwrap();
    for w in ["wuser", "wanswer", "wargs", "wresult"] {
        assert_eq!(found(&db, w).await.len(), 1, "{w} is found");
    }
    for w in ["wgate", "wmodel", "wstart", "wpres"] {
        assert!(found(&db, w).await.is_empty(), "{w} is not searched");
    }
    // an index from before 0082 held them: put those entries back, then run the migration again
    let sql = crate::db::MIGRATIONS
        .iter()
        .find(|m| m.name == "0082_search_lean")
        .unwrap()
        .sql;
    let left = db
        .write(move |c| {
            c.execute(
                "INSERT INTO event_search (rowid, body)
                 SELECT seq, body FROM events WHERE kind IN
                 ('gate.decided', 'model.call', 'tool.started', 'presentation.decided')",
                [],
            )?;
            let had = indexed(c, "wgate") + indexed(c, "wpres");
            c.execute_batch(sql)?;
            Ok((
                had,
                indexed(c, "wgate") + indexed(c, "wmodel") + indexed(c, "wpres"),
            ))
        })
        .await
        .unwrap();
    assert_eq!(left, (2, 0));
    assert_eq!(found(&db, "wresult").await.len(), 1, "the rest stays");
}
