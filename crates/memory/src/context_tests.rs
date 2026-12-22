//! Tests of what memory puts in the prompt: the always-there notes and the chunks found for a message.

use anybot_tools::NoContext;

use super::*;
use crate::notes::{self, NoteWrite};

fn db(name: &str) -> Db {
    let dir = anybot_store::scratch::path("memory-tests", name);
    Db::open(&dir).unwrap()
}

fn write(title: &str, body: &str, bot: i64, scope: &str, pinned: bool) -> NoteWrite {
    NoteWrite {
        title: Some(title.into()),
        body: body.into(),
        owner_bot: Some(bot),
        scope: Some(scope.into()),
        pinned: Some(pinned),
        made_by: "user".into(),
        author: "user".into(),
        ..NoteWrite::default()
    }
}

#[tokio::test]
async fn pinned_and_shared_notes_are_always_there_and_the_text_does_not_change() {
    // FR-mem-17, NFR-mem-7
    let db = db("ctx-pinned");
    notes::save(&db, write("關於你", "名字叫小明", 1, "all", false))
        .await
        .unwrap();
    notes::save(&db, write("習慣", "早上喝咖啡", 1, "bot", true))
        .await
        .unwrap();
    notes::save(&db, write("別人的", "別的 Bot 的事", 2, "bot", true))
        .await
        .unwrap();
    notes::save(&db, write("沒釘", "不會每次帶", 1, "bot", false))
        .await
        .unwrap();
    let a = Always::of(&db, 1).await.text();
    assert!(a.contains("名字叫小明") && a.contains("早上喝咖啡"));
    assert!(!a.contains("別的 Bot") && !a.contains("不會每次帶"));
    assert_eq!(a, Always::of(&db, 1).await.text());
    assert!(Always::of(&db, 3).await.text().contains("名字叫小明"));
}

#[tokio::test]
async fn a_message_brings_at_most_five_chunks_with_their_age_and_not_the_pinned_ones() {
    // FR-mem-18
    let db = db("ctx-found");
    for i in 0..7 {
        notes::save(
            &db,
            write(&format!("合約{i}"), "合約內容 簽約日期", 1, "bot", false),
        )
        .await
        .unwrap();
    }
    notes::save(
        &db,
        write("釘著的合約", "合約內容 簽約日期", 1, "bot", true),
    )
    .await
    .unwrap();
    let found = found_text(&db, None, 1, "合約內容", crate::now_ms()).await;
    let t = found.text();
    assert_eq!(found.items.len(), 5);
    assert!(found.items[0]["title"].is_string() && found.items[0]["place"] == 1);
    assert_eq!(t.matches("〔合約").count(), 5);
    assert!(!t.contains("釘著的合約"));
    assert!(t.contains("今天"));
    let none = found_text(&db, None, 1, "完全無關的話題", crate::now_ms()).await;
    assert!(none.pieces.is_empty() && none.items.is_empty());
    let ctx = MemoryContext::new(db.clone(), std::sync::Arc::new(NoContext));
    assert!(
        ctx.memory_for_message(1, "合約內容")
            .await
            .text()
            .contains("〔合約")
    );
    assert!(ctx.memory_pinned(1).await.contains("釘著的合約"));
    assert!(ctx.skills_index(1).await.is_empty());
}

// FR-mem-18, FR-mem-29: each message also finds chunks by meaning, and says so
#[tokio::test]
async fn a_message_finds_a_note_by_meaning_and_the_record_says_why() {
    let db = db("ctx-meaning");
    notes::save(&db, write("王小明", "大學同學，手機 0912", 1, "bot", false))
        .await
        .unwrap();
    let sem = crate::semantic::Semantic::new(
        db.clone(),
        std::sync::Arc::new(anybot_tools::test_support::WordsEmbedder::new("w")),
    );
    sem.sync().await.unwrap();
    let ctx = MemoryContext::new(db.clone(), std::sync::Arc::new(NoContext)).with_meaning(sem);
    let got = ctx.memory_for_message(1, "電話幾號").await;
    assert!(got.text().contains("〔王小明"));
    assert_eq!(got.items[0]["vec_rank"], 1);
    assert!(got.items[0]["similarity"].as_f64().unwrap() > 0.9);
}
