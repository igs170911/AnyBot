//! Tests of the tidying suggestions: alike notes, idle notes, pinned cost, merging.

use anybot_store::{Db, MemFilter};

use super::*;

fn db(name: &str) -> Db {
    let dir = anybot_store::scratch::path("memory-tests", name);
    Db::open(&dir).unwrap()
}

fn write(title: &str, body: &str) -> NoteWrite {
    NoteWrite {
        title: Some(title.into()),
        body: body.into(),
        owner_bot: Some(1),
        made_by: "bot".into(),
        author: "bot:1".into(),
        ..NoteWrite::default()
    }
}

#[tokio::test]
async fn alike_notes_are_suggested_and_different_ones_are_not() {
    // FR-mem-34
    let db = db("suggest-alike");
    notes::save(&db, write("王小明", "A 公司負責合約，電話 0988-111-222"))
        .await
        .unwrap();
    notes::save(
        &db,
        write("王小明（舊）", "A 公司負責合約，電話 0988-111-222"),
    )
    .await
    .unwrap();
    notes::save(&db, write("咖啡", "喜歡手沖，不加糖"))
        .await
        .unwrap();
    let s = suggest(&db, crate::now_ms(), None, None).await.unwrap();
    assert_eq!(s.similar.len(), 1);
    assert_eq!(s.similar[0].0.title, "王小明");
    assert!(s.idle.is_empty());
}

#[tokio::test]
async fn a_note_untouched_for_half_a_year_is_idle_unless_pinned() {
    // FR-mem-34
    let db = db("suggest-idle");
    let a = notes::save(&db, write("舊事", "很久以前的事"))
        .await
        .unwrap();
    let b = notes::save(
        &db,
        NoteWrite {
            pinned: Some(true),
            ..write("釘著", "一直帶著")
        },
    )
    .await
    .unwrap();
    let later = crate::now_ms() + IDLE_MS + 1000;
    let s = suggest(&db, later, None, None).await.unwrap();
    let ids: Vec<i64> = s.idle.iter().map(|n| n.id).collect();
    assert_eq!(ids, [a.id]);
    assert_ne!(ids, [b.id]);
}

#[tokio::test]
async fn merging_keeps_both_texts_in_one_note_and_deletes_the_other() {
    // FR-mem-34
    let db = db("suggest-merge");
    let a = notes::save(&db, write("甲", "第一行")).await.unwrap();
    let b = notes::save(&db, write("乙", "第二行")).await.unwrap();
    let m = merge(&db, a.id, b.id, "user").await.unwrap();
    assert!(m.body.contains("第一行") && m.body.contains("第二行"));
    let gone = db
        .memory_list(MemFilter {
            deleted: true,
            ..MemFilter::default()
        })
        .await
        .unwrap();
    assert_eq!(gone[0].id, b.id);
}

#[tokio::test]
async fn pinned_notes_cost_tokens() {
    // FR-mem-17, FR-mem-34
    let db = db("suggest-tokens");
    assert_eq!(pinned_tokens(&db, None, None).await.unwrap(), 0);
    notes::save(
        &db,
        NoteWrite {
            pinned: Some(true),
            ..write("釘著", "一二三四五六七八九十")
        },
    )
    .await
    .unwrap();
    assert!(pinned_tokens(&db, None, None).await.unwrap() >= 12);
    assert_eq!(tokens("abcdefgh"), 2);
}

#[tokio::test]
async fn suggestions_and_pinned_cost_follow_the_scope() {
    // FR-mem-34
    let db = db("suggest-scope");
    let shared = |title: &str, body: &str| NoteWrite {
        owner_bot: None,
        scope: Some("all".into()),
        pinned: Some(true),
        ..write(title, body)
    };
    notes::save(&db, write("王小明", "A 公司負責合約，電話 0988-111-222"))
        .await
        .unwrap();
    notes::save(
        &db,
        write("王小明（舊）", "A 公司負責合約，電話 0988-111-222"),
    )
    .await
    .unwrap();
    notes::save(&db, shared("咖啡", "喜歡手沖，不加糖一二三四五六七八九十"))
        .await
        .unwrap();
    let now = crate::now_ms();
    let own = suggest(&db, now, Some("bot".into()), Some(1))
        .await
        .unwrap();
    assert_eq!(own.similar.len(), 1);
    let about_you = suggest(&db, now, Some("all".into()), None).await.unwrap();
    assert!(about_you.similar.is_empty());
    assert_eq!(
        pinned_tokens(&db, Some("bot".into()), Some(1))
            .await
            .unwrap(),
        0
    );
    assert!(pinned_tokens(&db, Some("all".into()), None).await.unwrap() >= 12);
}

use proptest::prelude::*;

proptest! {
    // INV-tok-1: the token guess of a text is 0 for nothing, never goes down when text is
    // added, and joining two texts never costs more than the two apart (so a long prompt is
    // never guessed smaller than a part of it, and cutting it up never hides a cost).
    #[test]
    fn the_token_guess_only_grows_with_the_text(a in ".{0,60}", b in ".{0,60}") {
        let joined = format!("{a}{b}");
        let f = crate::suggest::tokens;
        prop_assert_eq!(f(""), 0);
        prop_assert!(f(&joined) >= f(&a).max(f(&b)));
        prop_assert!(f(&joined) <= f(&a) + f(&b));
    }
}
