//! The file table: copy in once by hash, kinds, listing, views, clean-up.

use std::path::Path;

use serde_json::json;

use crate::test_support::temp_dir;
use crate::{Attachment, Db, FileFilter, NewEvent, NewFile};

fn new_file(name: &str, bot: i64) -> NewFile {
    NewFile {
        name: name.into(),
        bot_id: bot,
        thread_id: Some(7),
        machine: "host".into(),
    }
}

fn write(dir: &Path, name: &str, data: &[u8]) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, data).unwrap();
    p
}

// NFR-out-5
#[tokio::test]
async fn the_same_content_is_kept_once() {
    let dir = temp_dir("files-dedupe");
    let db = Db::open(&dir).unwrap();
    let a = write(&dir, "a.txt", b"hello world");
    let first = db
        .import_file(a.clone(), new_file("a.txt", 1), false)
        .await
        .unwrap();
    let second = db
        .import_file(a, new_file("copy.txt", 1), false)
        .await
        .unwrap();
    assert_ne!(first.id, second.id, "two cards, one content");
    assert_eq!(first.sha256, second.sha256);
    assert_eq!(first.sha256.len(), 64);
    assert_eq!(std::fs::read(db.file_path(&first)).unwrap(), b"hello world");
    let blobs = std::fs::read_dir(dir.join("files")).unwrap().count();
    assert_eq!(blobs, 1, "no temp files left either");
    let usage = db.files_usage().await.unwrap();
    assert_eq!((usage.bytes, usage.files), (11, 2));
}

// FR-out-9
#[tokio::test]
async fn listing_filters_searches_and_pages() {
    let dir = temp_dir("files-list");
    let db = Db::open(&dir).unwrap();
    let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1];
    for i in 0..7 {
        let (name, data): (String, Vec<u8>) = match i % 3 {
            0 => (format!("pic{i}.png"), png.to_vec()),
            1 => (format!("note{i}.md"), format!("# {i}").into_bytes()),
            _ => (format!("data{i}.csv"), format!("a,b\n{i},2").into_bytes()),
        };
        let src = write(&dir, &name, &data);
        db.import_file(src, new_file(&name, 1 + i64::from(i % 2)), true)
            .await
            .unwrap();
    }
    let all = db.list_files(FileFilter::default(), 3).await.unwrap();
    assert_eq!(all.len(), 3);
    assert!(all[0].n > all[1].n);
    let rest = db
        .list_files(
            FileFilter {
                after: all.last().map(|f| f.n),
                ..Default::default()
            },
            50,
        )
        .await
        .unwrap();
    assert_eq!(rest.len(), 4);
    let images = db
        .list_files(
            FileFilter {
                kind: Some("image".into()),
                ..Default::default()
            },
            50,
        )
        .await
        .unwrap();
    assert_eq!(images.len(), 3);
    assert!(images.iter().all(|f| f.mime == "image/png"));
    let by_name = db
        .list_files(
            FileFilter {
                query: Some("note".into()),
                ..Default::default()
            },
            50,
        )
        .await
        .unwrap();
    assert_eq!(by_name.len(), 2);
    let bot2 = db
        .list_files(
            FileFilter {
                bot_id: Some(2),
                ..Default::default()
            },
            50,
        )
        .await
        .unwrap();
    assert_eq!(bot2.len(), 3);
}

// FR-out-8
#[tokio::test]
async fn views_make_the_second_tick_once_per_device() {
    let dir = temp_dir("files-views");
    let db = Db::open(&dir).unwrap();
    let f = db
        .import_file(write(&dir, "x.txt", b"x"), new_file("x.txt", 1), false)
        .await
        .unwrap();
    assert!(!f.viewed);
    assert!(db.record_file_view(&f.id, "dev1").await.unwrap());
    assert!(!db.record_file_view(&f.id, "dev1").await.unwrap());
    assert!(db.record_file_view(&f.id, "dev2").await.unwrap());
    assert!(db.get_file(&f.id).await.unwrap().unwrap().viewed);
    assert_eq!(db.file_views(&f.id).await.unwrap().len(), 2);
    let seen = db.read_since(0, 100).await.unwrap();
    assert_eq!(
        seen.iter().filter(|e| e.data.kind == "file.viewed").count(),
        2
    );
}

#[tokio::test]
async fn attachments_become_inbox_files_and_orphans_are_cleaned() {
    let dir = temp_dir("files-attach");
    let db = Db::open(&dir).unwrap();
    for id in ["aa", "bb"] {
        let a = Attachment {
            id: id.into(),
            name: format!("{id}.txt"),
            bytes: 3,
            mime: "application/octet-stream".into(),
            image: false,
        };
        db.add_attachment(a, id.as_bytes().to_vec()).await.unwrap();
    }
    // a third attachment shares the bytes of the one that is sent
    let c = Attachment {
        id: "cc".into(),
        name: "cc.txt".into(),
        bytes: 2,
        mime: "application/octet-stream".into(),
        image: false,
    };
    db.add_attachment(c, b"aa".to_vec()).await.unwrap();
    let body =
        json!({ "text": "see", "attachments": [{ "id": "aa", "name": "aa.txt", "bytes": 3 }] });
    let mut e = NewEvent::new("chat.user", "user", body.to_string());
    e.bot_id = Some(1);
    e.thread_id = Some(7);
    db.append(e).await.unwrap();
    let files = db
        .list_files(
            FileFilter {
                dir: Some("in".into()),
                ..Default::default()
            },
            10,
        )
        .await
        .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].sha256.len(), 64);
    assert_eq!((files[0].kind.as_str(), files[0].bot_id), ("doc", 1));
    // nothing is old enough yet
    assert_eq!(db.clean_orphan_attachments().await.unwrap(), 0);
}

// FR-out-13
#[tokio::test]
async fn orphans_go_after_a_day_and_sent_attachments_stay() {
    let dir = temp_dir("files-orphans");
    let db = Db::open(&dir).unwrap();
    for id in ["aa", "bb"] {
        let a = Attachment {
            id: id.into(),
            name: format!("{id}.txt"),
            bytes: 3,
            mime: "application/octet-stream".into(),
            image: false,
        };
        db.add_attachment(a, id.as_bytes().to_vec()).await.unwrap();
    }
    // a third attachment shares the bytes of the one that is sent
    let c = Attachment {
        id: "cc".into(),
        name: "cc.txt".into(),
        bytes: 2,
        mime: "application/octet-stream".into(),
        image: false,
    };
    db.add_attachment(c, b"aa".to_vec()).await.unwrap();
    let body =
        json!({ "text": "see", "attachments": [{ "id": "aa", "name": "aa.txt", "bytes": 3 }] });
    let mut e = NewEvent::new("chat.user", "user", body.to_string());
    e.bot_id = Some(1);
    e.thread_id = Some(7);
    db.append(e).await.unwrap();
    // two days pass
    let raw = rusqlite::Connection::open(db.path()).unwrap();
    raw.execute(
        "UPDATE attachments SET created_ms = created_ms - 172800000",
        [],
    )
    .unwrap();
    assert_eq!(db.clean_orphan_attachments().await.unwrap(), 2);
    assert!(db.get_attachment("bb").await.unwrap().is_none());
    assert!(db.get_attachment("cc").await.unwrap().is_none());
    assert!(!dir.join("files").join(super::sha_hex(b"bb")).exists());
    assert!(db.get_attachment("aa").await.unwrap().is_some());
    // shared with the sent one: the bytes stay
    assert!(dir.join("files").join(super::sha_hex(b"aa")).exists());
    assert_eq!(
        db.read_attachment("aa").await.unwrap(),
        Some(b"aa".to_vec())
    );
}

// NFR-out-4
#[tokio::test]
async fn a_copy_that_fails_midway_leaves_no_half_file() {
    let dir = temp_dir("files-cut");
    let db = Db::open(&dir).unwrap();
    // a folder opens but cannot be read: the copy fails after its temp file exists
    let bad = dir.join("folder");
    std::fs::create_dir_all(&bad).unwrap();
    let r = db.import_file(bad, new_file("x.bin", 1), false).await;
    assert!(r.is_err());
    let left: Vec<_> = std::fs::read_dir(dir.join("files"))
        .unwrap()
        .flatten()
        .collect();
    assert!(left.is_empty(), "nothing stays in files/: {left:?}");
    assert_eq!(db.files_usage().await.unwrap().files, 0);
}

// NFR-out-4
#[tokio::test]
async fn stale_temp_files_are_cleaned_and_fresh_ones_kept() {
    let dir = temp_dir("files-stale");
    let db = Db::open(&dir).unwrap();
    let files = dir.join("files");
    std::fs::create_dir_all(&files).unwrap();
    let old = files.join("tmp-old");
    let fresh = files.join("tmp-fresh");
    let blob = files.join("abcdef");
    for p in [&old, &fresh, &blob] {
        std::fs::write(p, b"x").unwrap();
    }
    let back = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 3600);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(back)
        .unwrap();
    db.clean_orphan_attachments().await.unwrap();
    assert!(!old.exists(), "a cut-off copy from long ago is removed");
    assert!(fresh.exists(), "one that may still be written stays");
    assert!(blob.exists(), "real files are never touched");
}

#[tokio::test]
async fn an_attachment_is_written_whole_or_not_at_all() {
    let dir = temp_dir("attach-whole");
    let db = Db::open(&dir).unwrap();
    let a = Attachment {
        id: "ab12".into(),
        name: "a.txt".into(),
        bytes: 3,
        mime: "text/plain".into(),
        image: false,
    };
    db.add_attachment(a.clone(), b"abc".to_vec()).await.unwrap();
    // the same id again fails on the row: the file of the first stays whole
    assert!(db.add_attachment(a, b"zzz".to_vec()).await.is_err());
    let names: Vec<String> = std::fs::read_dir(dir.join("files"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, [super::sha_hex(b"abc")], "no temp file");
}
