//! Unit tests for `imports`.
use serde_json::json;

use crate::test_support::temp_dir;
use crate::{Db, NewBot, NewEvent};

// FR-mig-6: what a batch made is found again for the same folder, until it is taken back
#[tokio::test]
async fn the_mapping_finds_earlier_imports_of_the_same_folder() {
    let db = Db::open(&temp_dir("imports-map")).unwrap();
    let b = db.import_start("/old").await.unwrap();
    db.import_record(b, "bot", "8", "12").await.unwrap();
    db.import_record(b, "thread", "bot:8:open", "40")
        .await
        .unwrap();
    assert_eq!(
        db.import_found("/old", "bot", "8")
            .await
            .unwrap()
            .as_deref(),
        Some("12")
    );
    assert_eq!(db.import_found("/other", "bot", "8").await.unwrap(), None);
    db.import_finish(b, "done", Some(json!({ "bots": 1 })))
        .await
        .unwrap();
    let items = db.import_items(b).await.unwrap();
    assert_eq!(
        items.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(),
        ["bot", "thread"]
    );
    let batch = db.import_batch(b).await.unwrap().unwrap();
    assert_eq!(
        (batch.state.as_str(), batch.report["bots"].as_i64()),
        ("done", Some(1))
    );
    assert!(batch.finished_ms.is_some());
    db.import_finish(b, "undone", None).await.unwrap();
    assert_eq!(db.import_found("/old", "bot", "8").await.unwrap(), None);
    assert_eq!(db.import_batches(10).await.unwrap()[0].report["bots"], 1);
}

#[tokio::test]
async fn append_all_writes_every_event_and_indexes_imported_text() {
    let db = Db::open(&temp_dir("imports-append")).unwrap();
    let bot = db
        .create_bot(NewBot {
            name: "A".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("A"),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap();
    let thread = db.create_thread(bot.id).await.unwrap().unwrap();
    let mut events = Vec::new();
    for i in 0..3 {
        let body = json!({ "role": "user", "text": format!("hello number {i}"), "at": 1_700_000_000_000_i64 + i });
        let mut e = NewEvent::new("chat.imported", "import", body.to_string());
        e.thread_id = Some(thread.id);
        e.bot_id = Some(bot.id);
        events.push(e);
    }
    let seqs = db.append_all(events).await.unwrap();
    assert_eq!(seqs.len(), 3);
    let hits = db.search_messages("number 2", None, 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    let starts = db
        .thread_message_starts(thread.id, u64::MAX, 10)
        .await
        .unwrap();
    assert_eq!(starts.len(), 3);
}
