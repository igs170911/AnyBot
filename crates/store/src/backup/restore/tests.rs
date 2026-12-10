//! Tests of checking backups and putting them back.

use std::path::Path;
use std::sync::Arc;

use rusqlite::Connection;

use super::super::list_backups;
use super::*;
use crate::test_support::temp_dir;
use crate::{Db, FileSource, NewEvent, Vault, backup_key};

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

// FR-set-24, NFR-set-5: back on the same computer, what changed since is gone
#[tokio::test]
async fn restoring_goes_back_to_that_moment() {
    let dir = temp_dir("backup-same");
    let db = Db::open(&dir).unwrap();
    db.append(note("kept")).await.unwrap();
    std::fs::create_dir_all(dir.join("files")).unwrap();
    std::fs::write(dir.join("files/f00d"), b"attached").unwrap();
    let made = db.backup_into(&dir.join("backups"), "b.db").await.unwrap();
    db.append(note("later")).await.unwrap();
    std::fs::remove_file(dir.join("files/f00d")).unwrap();
    let c = inspect(&made.info.path).unwrap();
    assert!(vault(&dir).opens_backup(&c).await.unwrap());
    stage_restore(&dir, &made.info.path, None).unwrap();
    // still the old data until the next start
    assert_eq!(notices(&db).await.len(), 2);
    drop(db);
    let db = Db::open(&dir).unwrap();
    let got = notices(&db).await;
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("kept"));
    assert_eq!(std::fs::read(dir.join("files/f00d")).unwrap(), b"attached");
    assert!(!dir.join(RESTORE_DIR).exists());
    // the tables that only belong to a backup are gone
    let conn = Connection::open(dir.join("anybot.db")).unwrap();
    let n: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name IN ('backup_files', 'backup_meta')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0);
}

// FR-set-24, NFR-set-5: on another computer the recovery key opens the secrets
#[tokio::test]
async fn another_computer_needs_the_recovery_key() {
    let (a, b) = (temp_dir("backup-a"), temp_dir("backup-b"));
    let db_a = Db::open(&a).unwrap();
    let va = vault(&a);
    let id = va.put(&db_a, "k", CANARY).await.unwrap();
    let words = va.recovery_words(&db_a).await.unwrap();
    let made = db_a.backup_into(&a.join("backups"), "a.db").await.unwrap();

    let db_b = Db::open(&b).unwrap();
    let vb = vault(&b);
    vb.put(&db_b, "own", "other-value").await.unwrap();
    let c = inspect(&made.info.path).unwrap();
    assert!(!vb.opens_backup(&c).await.unwrap());
    let other = vb.recovery_words(&db_b).await.unwrap();
    let wrong = backup_key(&other, &c).unwrap_err().to_string();
    assert!(wrong.contains("restore_wrong_key"), "{wrong}");
    let key = backup_key(&words, &c).unwrap();
    stage_restore(&b, &made.info.path, Some(&key)).unwrap();
    drop(db_b);
    let db_b = Db::open(&b).unwrap();
    let vb = vault(&b);
    assert_eq!(
        vb.reveal_for_request(&db_b, id).await.unwrap().as_deref(),
        Some(CANARY)
    );
    // the old key is kept beside, for the copy taken before the restore
    let kept: Vec<String> = std::fs::read_dir(&b)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("master.key.before-restore-"))
        .collect();
    assert_eq!(kept.len(), 1);
}

// FR-set-24: a restore cut off while it was made is thrown away; one cut off
// while it was swapped in is finished
#[tokio::test]
async fn a_cut_off_restore_is_dropped_or_finished() {
    let dir = temp_dir("backup-cut");
    let db = Db::open(&dir).unwrap();
    db.append(note("old")).await.unwrap();
    let made = db.backup_into(&dir.join("backups"), "b.db").await.unwrap();
    db.append(note("new")).await.unwrap();
    drop(db);
    // no ready mark: thrown away, the data stays
    std::fs::create_dir_all(dir.join(RESTORE_DIR)).unwrap();
    std::fs::copy(
        &made.info.path,
        dir.join(RESTORE_DIR).join("anybot.db.part"),
    )
    .unwrap();
    let db = Db::open(&dir).unwrap();
    assert_eq!(notices(&db).await.len(), 2);
    assert!(!dir.join(RESTORE_DIR).exists());
    // ready, and the swap already half done (the log removed): it is finished
    stage_restore(&dir, &made.info.path, None).unwrap();
    drop(db);
    for side in ["anybot.db-wal", "anybot.db-shm"] {
        let _ = std::fs::remove_file(dir.join(side));
    }
    assert!(finish_restore(&dir).unwrap());
    assert!(!finish_restore(&dir).unwrap());
    let db = Db::open(&dir).unwrap();
    assert_eq!(notices(&db).await.len(), 1);
    assert_eq!(list_backups(&dir.join("backups")).len(), 1);
}

fn write(path: &Path, sql: &str) {
    let c = Connection::open(path).unwrap();
    c.execute_batch(sql).unwrap();
}

fn code(path: &Path) -> &'static str {
    match inspect(path) {
        Err(Error::BadBackup(c)) => c,
        other => panic!("{other:?}"),
    }
}

// FR-set-24: what is not a usable backup is refused before anything changes
#[tokio::test]
async fn files_that_are_not_backups_are_refused() {
    let dir = temp_dir("backup-bad");
    let db = Db::open(&dir).unwrap();
    let made = db.backup_into(&dir.join("backups"), "b.db").await.unwrap();
    let junk = dir.join("junk.db");
    std::fs::write(&junk, vec![7u8; 4096]).unwrap();
    assert_eq!(code(&junk), "backup_not_db");
    let other = dir.join("other.db");
    write(&other, "PRAGMA user_version = 3; CREATE TABLE t (x);");
    assert_eq!(code(&other), "backup_not_anybot");
    let newer = dir.join("newer.db");
    export_portable(&made.info.path, &newer).unwrap();
    write(&newer, "PRAGMA user_version = 99999;");
    assert_eq!(code(&newer), "backup_too_new");
    let climbing = dir.join("climb.db");
    export_portable(&made.info.path, &climbing).unwrap();
    write(
        &climbing,
        "INSERT INTO backup_files (name, data) VALUES ('../../x', x'00');",
    );
    assert_eq!(code(&climbing), "backup_broken");
    // a compressed one that lists a name pointing elsewhere is refused the same way
    let evil = dir.join("evil.db.zst");
    packed::write(
        &climbing,
        &packed::Header {
            at_ms: 1,
            files: vec!["../../x".to_owned()],
        },
        &evil,
    )
    .unwrap();
    assert!(inspect(&evil).is_err());
    assert!(stage_restore(&dir, &evil, None).is_err());
    // one cut off in the middle is refused, and nothing is staged
    let bytes = std::fs::read(&made.info.path).unwrap();
    let cut = dir.join("cut.db.zst");
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    assert_eq!(code(&cut), "backup_broken");
    assert!(stage_restore(&dir, &cut, None).is_err());
    assert!(stage_restore(&dir, &climbing, None).is_err());
    assert!(!dir.join(RESTORE_DIR).join("ready").exists());
}

// FR-set-24: the port, listen address and https setting of this computer
// survive a restore of a backup that had other values
#[tokio::test]
async fn a_restore_keeps_this_computers_connection_settings() {
    use crate::{Target, ViewCtx};
    let (a, b) = (temp_dir("backup-keep-a"), temp_dir("backup-keep-b"));
    let db_a = Db::open(&a).unwrap();
    for (k, v) in [
        ("server.port", serde_json::json!(8100)),
        ("server.https", serde_json::json!(true)),
        ("backup.time", serde_json::json!("01:00")),
    ] {
        db_a.set_setting(k, Target::System, v, "t").await.unwrap();
    }
    let made = db_a.backup_into(&a.join("backups"), "a.db").await.unwrap();

    let db_b = Db::open(&b).unwrap();
    db_b.set_setting("server.port", Target::System, serde_json::json!(7900), "t")
        .await
        .unwrap();
    db_b.set_setting(
        "server.bind",
        Target::System,
        serde_json::json!("127.0.0.1"),
        "t",
    )
    .await
    .unwrap();
    stage_restore(&b, &made.info.path, None).unwrap();
    drop(db_b);
    let db_b = Db::open(&b).unwrap();
    let get = |k: &'static str| {
        let db = db_b.clone();
        async move { db.get_setting(k, ViewCtx::default()).await.unwrap().0 }
    };
    assert_eq!(get("server.port").await, 7900);
    assert_eq!(get("server.bind").await, "127.0.0.1");
    // never set here: not taken from the backup either
    assert_eq!(get("server.https").await, false);
    // everything else is the backup's
    assert_eq!(get("backup.time").await, "01:00");
}

// #687: a backup made before the compressed form (one plain file with its files in a table)
// is still listed, checked and restored, and one made now goes back with its files from the pool
#[tokio::test]
async fn old_plain_backups_and_new_compressed_ones_both_restore() {
    let dir = temp_dir("backup-both");
    let db = Db::open(&dir).unwrap();
    db.append(note("kept")).await.unwrap();
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let name = crate::files::sha_hex(b"attached");
    std::fs::write(dir.join("files").join(&name), b"attached").unwrap();
    let to = dir.join("backups");
    let made = db.backup_into(&to, "new.db.zst").await.unwrap();
    assert!(is_compressed(&made.info.path));
    let old = to.join("old.db");
    export_portable(&made.info.path, &old).unwrap();
    assert!(!is_compressed(&old));
    let names: Vec<String> = list_backups(&to).into_iter().map(|b| b.name).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"old.db".to_owned()) && names.contains(&"new.db.zst".to_owned()));
    assert_eq!(
        inspect(&old).unwrap().at_ms,
        inspect(&made.info.path).unwrap().at_ms
    );
    db.append(note("later")).await.unwrap();
    drop(db);
    for backup in [&old, &made.info.path] {
        std::fs::remove_file(dir.join("files").join(&name)).ok();
        stage_restore(&dir, backup, None).unwrap();
        assert!(finish_restore(&dir).unwrap());
        assert!(dir.join("files").join(&name).exists());
        let db = Db::open(&dir).unwrap();
        assert_eq!(notices(&db).await.len(), 1);
        drop(db);
    }
    // the pool is a copy: damaged there, the restore is refused and the data stays
    std::fs::write(to.join("files").join(&name), b"attacheD").unwrap();
    std::fs::remove_file(dir.join("files").join(&name)).unwrap();
    assert!(stage_restore(&dir, &made.info.path, None).is_err());
    assert!(!dir.join(RESTORE_DIR).join("ready").exists());
}
