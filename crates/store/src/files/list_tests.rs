//! Tests of listing files: each filter alone, paging, views and the usage summary.

use std::path::Path;

use proptest::prelude::*;

use crate::test_support::temp_dir;
use crate::{Db, FileFilter, FileRow, NewFile};

async fn add(
    db: &Db,
    dir: &Path,
    name: &str,
    data: &[u8],
    bot: i64,
    thread: Option<i64>,
) -> FileRow {
    let src = dir.join(format!("src-{name}"));
    std::fs::write(&src, data).unwrap();
    let new = NewFile {
        name: name.into(),
        bot_id: bot,
        thread_id: thread,
        machine: "host".into(),
    };
    db.import_file(src, new, true).await.unwrap()
}

fn names(rows: &[FileRow]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

#[tokio::test]
async fn nothing_is_listed_for_an_empty_table() {
    let db = Db::open(&temp_dir("flist-empty")).unwrap();
    assert!(
        db.list_files(FileFilter::default(), 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(db.get_file("nope").await.unwrap().is_none());
    let usage = db.files_usage().await.unwrap();
    assert_eq!((usage.bytes, usage.files), (0, 0));
    assert!(usage.biggest.is_empty());
}

#[tokio::test]
async fn files_come_newest_first_and_the_limit_cuts_the_list() {
    let dir = temp_dir("flist-order");
    let db = Db::open(&dir).unwrap();
    for n in ["a.txt", "b.txt", "c.txt"] {
        add(&db, &dir, n, n.as_bytes(), 1, None).await;
    }
    let all = db.list_files(FileFilter::default(), 10).await.unwrap();
    assert_eq!(names(&all), ["c.txt", "b.txt", "a.txt"]);
    let two = db.list_files(FileFilter::default(), 2).await.unwrap();
    assert_eq!(names(&two), ["c.txt", "b.txt"]);
    let f = FileFilter {
        after: Some(two[1].n),
        ..FileFilter::default()
    };
    assert_eq!(names(&db.list_files(f, 2).await.unwrap()), ["a.txt"]);
}

// FR-out-9
#[tokio::test]
async fn each_filter_narrows_the_list() {
    let dir = temp_dir("flist-filters");
    let db = Db::open(&dir).unwrap();
    add(&db, &dir, "photo.png", b"\x89PNG\r\n\x1a\nxx", 1, Some(10)).await;
    add(&db, &dir, "notes.md", b"# hi", 2, Some(11)).await;
    add(&db, &dir, "100%_done.txt", b"done", 2, None).await;
    let pick = |f: FileFilter| {
        let db = db.clone();
        async move { db.list_files(f, 50).await.unwrap() }
    };
    let by_bot = pick(FileFilter {
        bot_id: Some(2),
        ..Default::default()
    })
    .await;
    assert_eq!(names(&by_bot), ["100%_done.txt", "notes.md"]);
    let by_thread = pick(FileFilter {
        thread_id: Some(10),
        ..Default::default()
    })
    .await;
    assert_eq!(names(&by_thread), ["photo.png"]);
    let by_kind = pick(FileFilter {
        kind: Some("image".into()),
        ..Default::default()
    })
    .await;
    assert_eq!(names(&by_kind), ["photo.png"]);
    let by_dir = pick(FileFilter {
        dir: Some("in".into()),
        ..Default::default()
    })
    .await;
    assert!(by_dir.is_empty(), "nothing was attached by a person");
    let by_out = pick(FileFilter {
        dir: Some("out".into()),
        ..Default::default()
    })
    .await;
    assert_eq!(by_out.len(), 3);
}

#[tokio::test]
async fn the_name_search_ignores_empty_text_and_treats_wildcards_literally() {
    let dir = temp_dir("flist-query");
    let db = Db::open(&dir).unwrap();
    add(&db, &dir, "report.txt", b"1", 1, None).await;
    add(&db, &dir, "100%_done.txt", b"2", 1, None).await;
    add(&db, &dir, "1000x_done.txt", b"3", 1, None).await;
    let q = |text: &str| FileFilter {
        query: Some(text.into()),
        ..Default::default()
    };
    assert_eq!(
        db.list_files(q(""), 10).await.unwrap().len(),
        3,
        "empty text means no filter"
    );
    assert_eq!(
        names(&db.list_files(q("REP"), 10).await.unwrap()),
        ["report.txt"]
    );
    assert_eq!(
        names(&db.list_files(q("%_"), 10).await.unwrap()),
        ["100%_done.txt"]
    );
    assert!(db.list_files(q("zzz"), 10).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_time_window_includes_its_start_and_excludes_its_end() {
    let dir = temp_dir("flist-time");
    let db = Db::open(&dir).unwrap();
    let a = add(&db, &dir, "a.txt", b"a", 1, None).await;
    let b = add(&db, &dir, "b.txt", b"b", 1, None).await;
    let raw = rusqlite::Connection::open(db.path()).unwrap();
    raw.execute("UPDATE files SET created_ms = 1000 WHERE id = ?1", [&a.id])
        .unwrap();
    raw.execute("UPDATE files SET created_ms = 2000 WHERE id = ?1", [&b.id])
        .unwrap();
    let win = |from, to| FileFilter {
        from_ms: from,
        to_ms: to,
        ..Default::default()
    };
    assert_eq!(
        names(
            &db.list_files(win(Some(1000), Some(2000)), 10)
                .await
                .unwrap()
        ),
        ["a.txt"]
    );
    assert_eq!(
        names(&db.list_files(win(Some(1001), None), 10).await.unwrap()),
        ["b.txt"]
    );
    assert_eq!(
        db.list_files(win(None, Some(3000)), 10)
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn a_file_knows_whether_it_was_viewed_and_by_which_device() {
    let dir = temp_dir("flist-views");
    let db = Db::open(&dir).unwrap();
    let f = add(&db, &dir, "a.txt", b"a", 1, Some(3)).await;
    assert!(!db.get_file(&f.id).await.unwrap().unwrap().viewed);
    assert!(db.file_views(&f.id).await.unwrap().is_empty());
    db.create_device("d1".into(), "Phone".into(), "ua".into(), "h".into())
        .await
        .unwrap();
    assert!(db.record_file_view(&f.id, "d1").await.unwrap());
    assert!(
        !db.record_file_view(&f.id, "d1").await.unwrap(),
        "second look is not news"
    );
    assert!(db.record_file_view(&f.id, "gone-device").await.unwrap());
    assert!(db.get_file(&f.id).await.unwrap().unwrap().viewed);
    let views = db.file_views(&f.id).await.unwrap();
    let who: Vec<&str> = views.iter().map(|v| v.0.as_str()).collect();
    assert_eq!(who.len(), 2);
    assert!(who.contains(&"Phone"), "a known device shows its name");
    assert!(who.contains(&"gone-device"), "an unknown one shows its id");
}

// FR-out-14
#[tokio::test]
async fn usage_counts_each_content_once_and_lists_the_five_biggest() {
    let dir = temp_dir("flist-usage");
    let db = Db::open(&dir).unwrap();
    add(&db, &dir, "one.txt", &[b'x'; 10], 1, None).await;
    add(&db, &dir, "same.txt", &[b'x'; 10], 1, None).await;
    for (i, n) in [20_usize, 30, 40, 50, 60].iter().enumerate() {
        add(&db, &dir, &format!("f{i}.bin"), &vec![i as u8; *n], 1, None).await;
    }
    let u = db.files_usage().await.unwrap();
    assert_eq!(u.files, 7);
    assert_eq!(
        u.bytes,
        10 + 20 + 30 + 40 + 50 + 60,
        "the duplicate takes no more room"
    );
    let top: Vec<(&str, i64)> = u.biggest.iter().map(|(n, b)| (n.as_str(), *b)).collect();
    assert_eq!(
        top,
        [
            ("f4.bin", 60),
            ("f3.bin", 50),
            ("f2.bin", 40),
            ("f1.bin", 30),
            ("f0.bin", 20)
        ]
    );
}

// A name is searched for the text itself, whatever is in it: backslashes and wildcards too.
#[test]
fn a_file_is_found_by_any_part_of_its_name_and_only_by_that() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    proptest!(ProptestConfig::with_cases(48), |(w in "[ab\\\\%_]{1,5}", other in "[ab\\\\%_]{1,5}")| {
        let dir = temp_dir("flist-literal");
        let db = Db::open(&dir).unwrap();
        let found = rt.block_on(async {
            std::fs::write(dir.join("src"), b"x").unwrap();
            for name in [&w, &other] {
                let new = NewFile { name: format!("{name}.txt"), bot_id: 1, thread_id: None, machine: "host".into() };
                db.import_file(dir.join("src"), new, false).await.unwrap();
            }
            let f = FileFilter { query: Some(w.clone()), ..FileFilter::default() };
            db.list_files(f, 10).await.unwrap()
        });
        let hits = 1 + usize::from(other.contains(&w));
        prop_assert_eq!(found.len(), hits, "query {:?}", w);
        prop_assert!(found.iter().all(|r| r.name.contains(&w)));
    });
}
