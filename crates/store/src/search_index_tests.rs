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
}
