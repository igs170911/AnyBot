//! Tests of writing notes: chunks and links come from the text, an old chunk is kept as 「（以前）」, the index is rebuilt.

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
async fn a_note_gets_chunks_links_and_a_version() {
    // FR-mem-1, FR-mem-6
    let db = db("notes-save");
    let n = save(
        &db,
        write("王小明", "A 公司負責合約，電話 0988-111-222 [[A 公司]]"),
    )
    .await
    .unwrap();
    assert_eq!(
        (n.kind.as_str(), n.scope.as_str(), n.chunks),
        ("topic", "bot", 1)
    );
    let links = db.memory_links(n.id).await.unwrap();
    assert_eq!(links[0].title, "A 公司");
    assert_eq!(links[0].target, None, "待建立");
    assert!(matches!(
        save(&db, write("王小明", "x")).await,
        Err(Error::TitleTaken(_))
    ));
    assert!(matches!(
        save(&db, write(" ", "x")).await,
        Err(Error::BadTitle)
    ));
    let mut bad = write("甲", "x");
    bad.kind = Some("pet".into());
    assert!(matches!(save(&db, bad).await, Err(Error::BadKind(_))));
}

#[tokio::test]
async fn superseding_keeps_the_old_phone_as_before_and_the_versions_differ() {
    // FR-mem-3, 5
    let db = db("notes-supersede");
    let n = save(&db, write("王小明", "電話 0988-111-222"))
        .await
        .unwrap();
    let c = db.memory_chunks(n.id).await.unwrap()[0].id;
    let n = edit_chunk(
        &db,
        c,
        Edit::Supersede("電話 0912-333-444".into()),
        "bot:1",
        None,
    )
    .await
    .unwrap();
    let chunks = db.memory_chunks(n.id).await.unwrap();
    assert_eq!(chunks.len(), 2);
    assert!(!chunks[0].stale && chunks[1].stale);
    assert!(chunks[1].body.contains("0988"));
    let versions = db.memory_versions(n.id).await.unwrap();
    assert_eq!(versions.len(), 2);
    assert!(versions[1].body.contains("0988") && !versions[1].body.contains("0912"));
}

#[tokio::test]
async fn removing_the_last_chunk_deletes_the_note() {
    let db = db("notes-remove");
    let n = save(&db, write("甲", "only")).await.unwrap();
    let c = db.memory_chunks(n.id).await.unwrap()[0].id;
    let n = edit_chunk(&db, c, Edit::Remove, "user", None)
        .await
        .unwrap();
    assert!(n.deleted_ms.is_some());
}

#[tokio::test]
async fn the_index_is_made_again_from_the_versions() {
    // FR-mem-9
    let db = db("notes-rebuild");
    let n = save(&db, write("王小明", "負責合約")).await.unwrap();
    db.memory_clear_index().await.unwrap();
    let q = crate::text::match_expr(&crate::text::query_terms("合約")).unwrap();
    assert!(
        db.memory_search_text(q.clone(), None, 5)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(rebuild(&db).await.unwrap(), 1);
    assert_eq!(db.memory_search_text(q, None, 5).await.unwrap().len(), 1);
    assert_eq!(
        db.memory_versions(n.id).await.unwrap().len(),
        1,
        "no new version"
    );
    assert!(db.memory_list(MemFilter::default()).await.unwrap().len() == 1);
}

// INV-mem-10
#[tokio::test]
async fn a_note_an_older_version_cut_inside_a_link_is_cut_again_and_stays_as_old_as_it_was() {
    let db = db("notes-recut");
    let whole = "https://s.shopee.tw/6AmGasI06z";
    let body = format!("{}\n- 防踢被：{whole}\n- 童裝", "字".repeat(470));
    let from = Origin {
        seq: 7,
        thread_id: Some(1),
        bot_id: None,
    };
    let n = save(
        &db,
        NoteWrite {
            from: Some(from),
            ..write("產品", &body)
        },
    )
    .await
    .unwrap();
    // as the old version left it: cut after 500 characters, wherever that is
    let at = body.char_indices().nth(500).unwrap().0;
    let old = |text: &str| ChunkIn {
        heading: "產品".into(),
        body: text.into(),
        stale: false,
        index: String::new(),
    };
    index_again(&db, &n, vec![old(&body[..at]), old(&body[at..])], vec![])
        .await
        .unwrap();
    let cut = db.memory_chunks(n.id).await.unwrap();
    assert!(cut.iter().all(|c| !c.body.contains(whole)), "{cut:?}");

    assert_eq!(recut(&db).await.unwrap(), 1);
    let now = db.memory_chunks(n.id).await.unwrap();
    assert!(now.iter().any(|c| c.body.contains(whole)), "{now:?}");
    let ids = now.iter().map(|c| c.id).collect();
    let sources = db.memory_sources(ids).await.unwrap();
    assert!(sources.iter().any(|s| s.message_seq == 7), "{sources:?}");
    let after = db.memory_note(n.id).await.unwrap().unwrap();
    assert_eq!((after.updated_ms, after.body), (n.updated_ms, body));
    assert_eq!(db.memory_versions(n.id).await.unwrap().len(), 1);
    assert_eq!(recut(&db).await.unwrap(), 0, "nothing more to do");
}
