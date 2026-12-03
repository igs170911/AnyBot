//! Tests of the search: Simplified finds Traditional, two-character words, links, weights, the threshold.

use std::path::Path;

use anybot_store::Db;

use super::*;
use crate::notes::{NoteWrite, save};

fn db(name: &str) -> Db {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/memory-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Db::open(&dir).unwrap()
}

async fn note(db: &Db, title: &str, body: &str, pinned: bool) {
    save(
        db,
        NoteWrite {
            title: Some(title.into()),
            body: body.into(),
            owner_bot: Some(1),
            pinned: Some(pinned),
            made_by: "bot".into(),
            author: "bot:1".into(),
            ..NoteWrite::default()
        },
    )
    .await
    .unwrap();
}

fn ask(limit: usize) -> Ask {
    Ask {
        bot: Some(1),
        limit,
        now_ms: anybot_now(),
    }
}

fn anybot_now() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

#[tokio::test]
async fn simplified_finds_traditional_and_two_character_words_are_found() {
    // NFR-mem-8, FR-mem-13
    let db = db("search-s2t");
    note(&db, "王小明", "負責合約，聯繫電話 0988-111-222", false).await;
    for q in ["联系电话", "聯繫電話", "合约", "合約", "0988"] {
        let f = search(&db, q, ask(5)).await.unwrap();
        assert_eq!(f.len(), 1, "query {q}");
    }
    assert!(
        search(&db, "天氣", ask(5)).await.unwrap().is_empty(),
        "nothing related"
    );
    assert!(search(&db, "，。", ask(5)).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_chunk_that_shares_one_word_of_a_long_question_is_not_enough() {
    let db = db("search-gate");
    note(&db, "茶", "天氣很好，我喜歡喝烏龍茶", false).await;
    let f = search(&db, "請問下週的天氣預報會不會下雨呢", ask(5))
        .await
        .unwrap();
    assert!(f.is_empty());
}

#[tokio::test]
async fn links_bring_the_next_note_and_pins_rank_higher_and_stale_lower() {
    // FR-mem-14, FR-mem-15
    let db1 = db("search-links");
    note(&db1, "王小明", "負責合約 [[A 公司]]", false).await;
    note(&db1, "A 公司", "客戶，在台北，統編 12345678", false).await;
    let f = search(&db1, "王小明 合約", ask(5)).await.unwrap();
    assert_eq!(f[0].hit.title, "王小明");
    let linked = f
        .iter()
        .find(|x| x.hit.title == "A 公司")
        .expect("followed the link");
    assert_eq!(linked.why.via.as_deref(), Some("王小明"));
    assert!(linked.score < f[0].score);

    let db2 = db("search-weights");
    note(&db2, "甲", "咖啡 偏好", false).await;
    note(&db2, "乙", "咖啡 偏好", true).await;
    let f = search(&db2, "咖啡偏好", ask(5)).await.unwrap();
    assert_eq!(f[0].hit.title, "乙");
    assert!(f[0].why.pinned);
    let c = db2.memory_chunks(f[1].hit.chunk.note_id).await.unwrap()[0].id;
    crate::notes::edit_chunk(&db2, c, crate::notes::Edit::Stale, "user", None)
        .await
        .unwrap();
    let after = search(&db2, "咖啡偏好", ask(5)).await.unwrap();
    assert!(after.iter().find(|x| x.hit.title == "甲").unwrap().score < f[1].score);
}

#[test]
fn fusing_lists_adds_up_reciprocal_ranks() {
    let s = fuse(&[vec![1, 2], vec![2]]);
    assert!(s[&2] > s[&1], "in two lists beats first in one");
    assert!((fuse(&[vec![9]])[&9] - 1.0).abs() < 1e-9);
}
