//! Tests of the note tables: FTS5 is built in, saving keeps chunk ids and sources, links resolve, deleting is undone.

use super::{ChunkIn, MemFilter, MemSave, Origin};
use crate::Db;
use crate::test_support::temp_dir;

fn chunk(body: &str) -> ChunkIn {
    ChunkIn {
        heading: "h".into(),
        body: body.into(),
        stale: false,
        index: body.to_lowercase(),
    }
}

fn save(note: Option<i64>, title: &str, chunks: &[&str], links: &[&str]) -> MemSave {
    MemSave {
        note_id: note,
        title: Some(title.into()),
        kind: None,
        scope: None,
        owner_bot: Some(1),
        pinned: None,
        body: chunks.join("\n\n"),
        made_by: "bot".into(),
        author: "bot:1".into(),
        from: Some(Origin {
            seq: 7,
            thread_id: Some(2),
            bot_id: Some(1),
        }),
        new_version: true,
        chunks: chunks.iter().map(|c| chunk(c)).collect(),
        links: links.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[tokio::test]
async fn the_bundled_sqlite_has_fts5() {
    let db = Db::open(&temp_dir("mem-fts5")).unwrap();
    db.write(|c| {
        c.execute_batch(
            "CREATE VIRTUAL TABLE t USING fts5(x); INSERT INTO t (x) VALUES ('hello world');",
        )?;
        let n: i64 = c.query_row("SELECT COUNT(*) FROM t WHERE t MATCH 'hello'", [], |r| {
            r.get(0)
        })?;
        assert_eq!(n, 1);
        Ok(())
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_chunk_that_did_not_change_keeps_its_id_and_sources() {
    let db = Db::open(&temp_dir("mem-keep")).unwrap();
    let n = db
        .memory_save(save(None, "Ann", &["one", "two"], &[]))
        .await
        .unwrap();
    let before = db.memory_chunks(n.id).await.unwrap();
    assert_eq!(before.len(), 2);
    let n = db
        .memory_save(save(Some(n.id), "Ann", &["one", "three"], &[]))
        .await
        .unwrap();
    let after = db.memory_chunks(n.id).await.unwrap();
    assert_eq!(after[0].id, before[0].id, "same text, same number");
    assert_ne!(after[1].id, before[1].id);
    let src = db.memory_sources(vec![after[1].id]).await.unwrap();
    assert_eq!(src[0].message_seq, 7);
    assert_eq!(db.memory_versions(n.id).await.unwrap().len(), 2);
    // the same text again makes no new version
    db.memory_save(save(Some(n.id), "Ann", &["one", "three"], &[]))
        .await
        .unwrap();
    assert_eq!(db.memory_versions(n.id).await.unwrap().len(), 2);
}

#[tokio::test]
async fn links_resolve_to_live_notes_and_show_as_backlinks() {
    let db = Db::open(&temp_dir("mem-links")).unwrap();
    let a = db
        .memory_save(save(
            None,
            "Ann",
            &["works at [[Acme]]"],
            &["Acme", "Nowhere"],
        ))
        .await
        .unwrap();
    let links = db.memory_links(a.id).await.unwrap();
    assert!(links.iter().all(|l| l.target.is_none()), "待建立");
    let acme = db
        .memory_save(save(None, "ACME", &["a company"], &[]))
        .await
        .unwrap();
    let links = db.memory_links(a.id).await.unwrap();
    assert_eq!(links[0].target, Some(acme.id), "case does not matter");
    assert_eq!(links[1].target, None);
    assert_eq!(
        db.memory_backlinks(acme.id).await.unwrap(),
        vec![(a.id, "Ann".to_owned())]
    );
}

#[tokio::test]
async fn search_sees_only_what_the_bot_may_and_deleted_notes_are_kept_then_purged() {
    let db = Db::open(&temp_dir("mem-scope")).unwrap();
    let mine = db
        .memory_save(save(None, "Mine", &["tea"], &[]))
        .await
        .unwrap();
    let mut other = save(None, "Other", &["tea"], &[]);
    other.owner_bot = Some(2);
    db.memory_save(other).await.unwrap();
    let hits = db
        .memory_search_text("\"tea\"".into(), Some(1), 10)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(
        db.memory_search_text("\"tea\"".into(), None, 10)
            .await
            .unwrap()
            .len(),
        2
    );
    assert!(db.memory_delete(mine.id).await.unwrap());
    assert!(
        db.memory_search_text("\"tea\"".into(), Some(1), 10)
            .await
            .unwrap()
            .is_empty()
    );
    let gone = MemFilter {
        deleted: true,
        ..MemFilter::default()
    };
    assert_eq!(db.memory_list(gone.clone()).await.unwrap().len(), 1);
    assert!(db.memory_restore(mine.id).await.unwrap());
    assert!(db.memory_delete(mine.id).await.unwrap());
    assert_eq!(db.memory_purge(i64::MAX).await.unwrap(), 1);
    assert!(db.memory_list(gone).await.unwrap().is_empty());
    assert_eq!(db.memory_stats(None, None).await.unwrap().notes, 1);
}

// INV-post-1
#[tokio::test]
async fn the_links_a_bot_knows_are_those_of_the_notes_it_sees_each_once() {
    let db = Db::open(&temp_dir("mem-links")).unwrap();
    let (a, b) = ("https://a.tw/1", "https://a.tw/2");
    for (owner, body) in [
        (1, format!("{b} {a}")),
        (1, a.to_owned()),
        (2, "https://a.tw/3".to_owned()),
    ] {
        let mut n = save(None, &format!("n{}", body.len()), &[], &[]);
        n.owner_bot = Some(owner);
        n.body = body;
        db.memory_save(n).await.unwrap();
    }
    assert_eq!(db.note_links(1).await.unwrap(), [a, b]);
}
