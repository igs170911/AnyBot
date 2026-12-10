//! Tests of making, listing and pruning backups.

use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::test_support::temp_dir;
use crate::{Db, FileSource, NewEvent, Vault};

const CANARY: &str = "sk-canary-backup-0123456789";

fn note(text: &str) -> NewEvent {
    NewEvent::new(
        "chat.notice",
        "system",
        serde_json::json!({ "text": text }).to_string(),
    )
}

async fn notices(db: &Db) -> Vec<String> {
    db.read_since(0, 10_000)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.data.kind == "chat.notice")
        .map(|e| e.data.body)
        .collect()
}

fn vault(dir: &Path) -> Vault {
    Vault::new(Arc::new(FileSource::new(dir)))
}

fn put_file(dir: &Path, name: &str, body: &[u8]) {
    std::fs::create_dir_all(dir.join("files")).unwrap();
    std::fs::write(dir.join("files").join(name), body).unwrap();
}

// FR-set-23, NFR-set-4: a backup while writes go on; the writes are not held up
#[tokio::test(flavor = "multi_thread")]
async fn a_backup_is_made_while_writing_goes_on() {
    let dir = temp_dir("backup-live");
    let db = Db::open(&dir).unwrap();
    for i in 0..200 {
        db.append(note(&format!("before {i}"))).await.unwrap();
    }
    put_file(&dir, "abc123", b"a produced file");
    let writer = {
        let db = db.clone();
        tokio::spawn(async move {
            for i in 0..200 {
                db.append(note(&format!("during {i}"))).await.unwrap();
            }
        })
    };
    let made = db
        .backup_into(&dir.join("backups"), "anybot-a.db")
        .await
        .unwrap();
    writer.await.unwrap();
    assert_eq!(notices(&db).await.len(), 400);
    assert_eq!(made.files, 1);
    assert!(made.info.bytes > 0);
    let list = list_backups(&dir.join("backups"));
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "anybot-a.db");
    let c = inspect(&made.info.path).unwrap();
    assert_eq!(c.version, db.schema_version());
    // nothing half-written is left behind
    let mut names: Vec<String> = std::fs::read_dir(dir.join("backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["anybot-a.db", "files"]);
}

// NFR-sys-14: the secret's value is not in the backup, only its sealed form
#[tokio::test]
async fn secrets_stay_sealed_in_a_backup() {
    let dir = temp_dir("backup-sealed");
    let db = Db::open(&dir).unwrap();
    vault(&dir).put(&db, "k", CANARY).await.unwrap();
    let made = db.backup_into(&dir.join("backups"), "b.db").await.unwrap();
    let bytes = std::fs::read(&made.info.path).unwrap();
    let needle = CANARY.as_bytes();
    assert!(!bytes.windows(needle.len()).any(|w| w == needle));
    assert!(inspect(&made.info.path).unwrap().has_secrets());
    let key = std::fs::read(dir.join("master.key")).unwrap();
    assert!(!bytes.windows(key.len()).any(|w| w == key.as_slice()));
}

// FR-set-22: pruning keeps the newest of an older day and all of the newest
// day; other files in the folder are left alone
#[tokio::test]
async fn pruning_keeps_the_newest_of_a_day() {
    let dir = temp_dir("backup-prune");
    let db = Db::open(&dir).unwrap();
    let to = dir.join("backups");
    for n in ["1.db", "2.db", "3.db"] {
        db.backup_into(&to, n).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    std::fs::write(to.join("anybot-v3-1.db"), b"not ours").unwrap();
    let all = list_backups(&to);
    assert_eq!(all.len(), 3);
    let newest = all[0].at_ms;
    // the newest is "today"; the two before are "yesterday"
    assert_eq!(prune_backups(&to, &|ms| i64::from(ms >= newest)), 1);
    let left: Vec<String> = list_backups(&to).into_iter().map(|b| b.name).collect();
    assert_eq!(left, ["3.db", "2.db"]);
    assert!(to.join("anybot-v3-1.db").exists());
}

// a backup cut off half way leaves a .part; an old one goes when backups are
// pruned, one that may still be written stays
#[tokio::test]
async fn pruning_removes_parts_left_by_a_cut_off_backup() {
    let dir = temp_dir("backup-parts");
    let to = dir.join("backups");
    std::fs::create_dir_all(&to).unwrap();
    let old = to.join(".anybot-1.db.part");
    let fresh = to.join(".anybot-2.db.part");
    std::fs::write(&old, b"half").unwrap();
    std::fs::write(&fresh, b"half").unwrap();
    let day_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(day_ago)
        .unwrap();
    assert_eq!(prune_backups(&to, &|_| 0), 0);
    assert!(!old.exists());
    assert!(fresh.exists());
}

// NFR-set-4: 1 GB in at most 60 seconds
#[tokio::test(flavor = "multi_thread")]
#[ignore = "perf: run with `make perf`"]
async fn a_gigabyte_is_backed_up_within_a_minute() {
    let dir = temp_dir("backup-perf");
    let db = Db::open(&dir).unwrap();
    let chunk = "x".repeat(1_000_000);
    for _ in 0..10 {
        let mut batch = Vec::new();
        for _ in 0..100 {
            batch.push(note(&chunk));
        }
        for e in batch {
            db.append(e).await.unwrap();
        }
    }
    let made = db
        .backup_into(&dir.join("backups"), "big.db")
        .await
        .unwrap();
    println!("{} bytes in {:?}", made.info.bytes, made.took);
    assert!(made.info.bytes > 900_000_000);
    assert!(made.took.as_secs() <= 60, "{:?}", made.took);
}

// FR-set-22: the card reads how the last backup went
#[tokio::test]
async fn the_last_backup_event_is_found() {
    let db = Db::open(&temp_dir("backup-last")).unwrap();
    assert!(db.last_backup_event().await.unwrap().is_none());
    let body = serde_json::json!({ "dir": "/x", "why": "no", "auto": true });
    db.append(NewEvent::new("backup.failed", "system", body.to_string()))
        .await
        .unwrap();
    db.append(note("other")).await.unwrap();
    let got = db.last_backup_event().await.unwrap().unwrap();
    assert_eq!(got.data.kind, "backup.failed");
}

// #687: a stored file is kept once however many backups need it, and goes when no backup needs it
#[tokio::test]
async fn backups_share_their_files_and_pruning_frees_what_no_backup_needs() {
    let dir = temp_dir("backup-pool");
    let db = Db::open(&dir).unwrap();
    let (a, b) = (crate::files::sha_hex(b"one"), crate::files::sha_hex(b"two"));
    put_file(&dir, &a, b"one");
    let to = dir.join("backups");
    let first = db.backup_into(&to, "1.db.zst").await.unwrap();
    put_file(&dir, &b, b"two");
    db.backup_into(&to, "2.db.zst").await.unwrap();
    db.backup_into(&to, "3.db.zst").await.unwrap();
    let pool = to.join("files");
    assert_eq!(
        std::fs::read_dir(&pool).unwrap().count(),
        2,
        "two files, three backups"
    );
    // the first one needed only `a`: it is cheaper than a copy with everything in it
    assert_eq!(first.files, 1);
    // the files of a pruned backup stay while another needs them; a file nobody lists
    // goes once it has not been used for a while
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    let age = |n: &str| {
        std::fs::File::options()
            .append(true)
            .open(pool.join(n))
            .unwrap()
            .set_modified(old)
            .unwrap();
    };
    std::fs::write(pool.join("beef"), b"orphan").unwrap();
    age("beef");
    age(&a);
    age(&b);
    // every backup is a day of its own here: all of them are kept, the orphan goes
    assert_eq!(prune_backups(&to, &|ms| ms), 0);
    assert!(!pool.join("beef").exists(), "nobody lists it");
    assert!(pool.join(&a).exists() && pool.join(&b).exists());
    // no backup left: nothing needs the files
    std::fs::remove_file(to.join("1.db.zst")).unwrap();
    std::fs::remove_file(to.join("2.db.zst")).unwrap();
    std::fs::remove_file(to.join("3.db.zst")).unwrap();
    prune_backups(&to, &|ms| ms);
    assert_eq!(std::fs::read_dir(&pool).unwrap().count(), 0);
}

// the stale `.part` of a cut off backup includes the snapshot that was being compressed
#[tokio::test]
async fn a_cut_off_snapshot_is_removed_like_any_part() {
    let dir = temp_dir("backup-snapshot-part");
    let to = dir.join("backups");
    std::fs::create_dir_all(&to).unwrap();
    let snap = to.join(".anybot-1.db.zst.snapshot.part");
    std::fs::write(&snap, b"half").unwrap();
    let day_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    std::fs::File::options()
        .write(true)
        .open(&snap)
        .unwrap()
        .set_modified(day_ago)
        .unwrap();
    assert_eq!(prune_backups(&to, &|_| 0), 0);
    assert!(!snap.exists());
    // and a snapshot or plain copy beside a backup is never listed as one
    assert!(list_backups(&to).is_empty());
}
