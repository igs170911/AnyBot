//! Tests of the store.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::migrate::user_version;
use crate::{Db, MIGRATIONS, Migration};

pub(crate) fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/store-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const V1: Migration = Migration {
    name: "t1",
    sql: "CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (1);",
};
const V2: Migration = Migration {
    name: "t2",
    sql: "CREATE TABLE b (y INTEGER); INSERT INTO a VALUES (2);",
};
const BAD: Migration = Migration {
    name: "t3_bad",
    sql: "INSERT INTO a VALUES (3); THIS IS NOT SQL;",
};

fn backups(dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir.join("backups")) else {
        return Vec::new();
    };
    rd.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn fresh_db_is_at_latest_version() {
    let dir = temp_dir("fresh");
    let db = Db::open(&dir).unwrap();
    assert_eq!(db.schema_version(), MIGRATIONS.len() as u32);
    let conn = Connection::open(db.path()).unwrap();
    assert_eq!(user_version(&conn).unwrap(), MIGRATIONS.len() as u32);
    let n: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'events'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    assert!(backups(&dir).is_empty(), "fresh db needs no backup");
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
}

#[test]
fn upgrade_backs_up_first() {
    let dir = temp_dir("upgrade");
    Db::open_with(&dir, &[V1]).unwrap();
    assert!(backups(&dir).is_empty());
    let db = Db::open_with(&dir, &[V1, V2]).unwrap();
    assert_eq!(db.schema_version(), 2);
    let names = backups(&dir);
    assert_eq!(names.len(), 1);
    assert!(names[0].starts_with("anybot-v1-"), "{names:?}");
    let old = Connection::open(dir.join("backups").join(&names[0])).unwrap();
    assert_eq!(user_version(&old).unwrap(), 1);
    let n: i64 = old
        .query_row("SELECT count(*) FROM a", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}

#[test]
fn failed_upgrade_restores_backup() {
    let dir = temp_dir("failed");
    Db::open_with(&dir, &[V1]).unwrap();
    let err = Db::open_with(&dir, &[V1, V2, BAD]).unwrap_err();
    assert!(
        matches!(err, crate::Error::Migration { name: "t3_bad", .. }),
        "{err}"
    );
    let conn = Connection::open(dir.join("anybot.db")).unwrap();
    assert_eq!(user_version(&conn).unwrap(), 1);
    let tables: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'b'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0, "migration t2 must be undone");
    let rows: i64 = conn
        .query_row("SELECT count(*) FROM a", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1);
    assert_eq!(backups(&dir).len(), 1);
    // The old program still opens it.
    assert_eq!(Db::open_with(&dir, &[V1]).unwrap().schema_version(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_writes_never_lock() {
    let dir = temp_dir("concurrent");
    let db = Db::open(&dir).unwrap();
    let mut tasks = Vec::new();
    for t in 0..32 {
        let db = db.clone();
        tasks.push(tokio::spawn(async move {
            let mut seqs = Vec::new();
            for i in 0..50 {
                let seq = db
                    .write(move |conn| {
                        conn.execute(
                            "INSERT INTO events (at_ms, kind, actor, body, v) VALUES (?1, 'x', 'test', '{}', 1)",
                            [t * 1000 + i],
                        )?;
                        Ok(conn.last_insert_rowid())
                    })
                    .await
                    .unwrap();
                seqs.push(seq);
                // Reads run alongside the writes.
                let n = db
                    .read(|c| Ok(c.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))?))
                    .await
                    .unwrap();
                assert!(n >= 1);
            }
            seqs
        }));
    }
    let mut all = Vec::new();
    for t in tasks {
        all.extend(t.await.unwrap());
    }
    assert_eq!(all.len(), 1600);
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 1600, "seqs must be unique");
}

fn ev(n: usize) -> crate::NewEvent {
    crate::NewEvent::new("message", "user", format!("{{\"n\":{n}}}"))
}

#[tokio::test]
async fn events_are_ordered_by_seq() {
    let db = Db::open(&temp_dir("ordered")).unwrap();
    let mut seqs = Vec::new();
    for n in 0..20 {
        seqs.push(db.append(ev(n)).await.unwrap());
    }
    assert!(seqs.windows(2).all(|w| w[0] < w[1]));
    let got = db.read_since(0, 100).await.unwrap();
    assert_eq!(got.iter().map(|e| e.seq).collect::<Vec<_>>(), seqs);
    assert_eq!(got[3].data.body, "{\"n\":3}");
    assert_eq!(got[3].data.v, 1);
    assert_eq!(db.read_since(0, 5).await.unwrap().len(), 5);
}

#[tokio::test]
async fn read_since_returns_only_newer() {
    let db = Db::open(&temp_dir("since")).unwrap();
    let mut seqs = Vec::new();
    for n in 0..5 {
        seqs.push(db.append(ev(n)).await.unwrap());
    }
    let got = db.read_since(seqs[1], 100).await.unwrap();
    assert_eq!(got.iter().map(|e| e.seq).collect::<Vec<_>>(), seqs[2..]);
    assert!(db.read_since(seqs[4], 100).await.unwrap().is_empty());
}

#[tokio::test]
async fn append_with_same_client_id_stores_once() {
    let db = Db::open(&temp_dir("dedup")).unwrap();
    let mut e = ev(1);
    e.client_id = Some("c-1".into());
    e.thread_id = Some(7);
    let first = db.append(e.clone()).await.unwrap();
    let again = db.append(e).await.unwrap();
    assert_eq!(first, again);
    let other = db.append(ev(2)).await.unwrap();
    assert!(other > first);
    let got = db.read_since(0, 100).await.unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].data.thread_id, Some(7));
    assert_eq!(got[0].data.client_id.as_deref(), Some("c-1"));
}

#[tokio::test]
async fn broadcast_happens_after_commit() {
    let db = Db::open(&temp_dir("broadcast")).unwrap();
    let mut rx = db.subscribe();
    let writer = {
        let db = db.clone();
        tokio::spawn(async move {
            for n in 0..50 {
                db.append(ev(n)).await.unwrap();
            }
        })
    };
    for _ in 0..50 {
        let seq = rx.recv().await.unwrap();
        let got = db.read_since(seq - 1, 1).await.unwrap();
        assert_eq!(
            got.first().map(|e| e.seq),
            Some(seq),
            "seq {seq} not visible yet"
        );
    }
    writer.await.unwrap();
    // A de-duplicated append announces nothing.
    let mut e = ev(99);
    e.client_id = Some("same".into());
    let seq = db.append(e.clone()).await.unwrap();
    assert_eq!(rx.recv().await.unwrap(), seq);
    db.append(e).await.unwrap();
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
#[ignore = "perf: run with `make perf`"]
async fn append_is_under_1ms() {
    let db = Db::open(&temp_dir("perf")).unwrap();
    let mut times = Vec::new();
    for n in 0..1000 {
        let start = std::time::Instant::now();
        db.append(ev(n)).await.unwrap();
        times.push(start.elapsed());
    }
    times.sort_unstable();
    let median = times[times.len() / 2];
    println!("append median: {median:?}");
    assert!(
        median < std::time::Duration::from_millis(1),
        "median {median:?}"
    );
}

mod settings {
    use super::temp_dir;
    use crate::{Db, Error, Source, Target, ViewCtx};
    use serde_json::json;

    fn bot(id: i64) -> ViewCtx {
        ViewCtx {
            bot: Some(id),
            device: None,
        }
    }

    #[tokio::test]
    async fn bot_value_wins_over_default() {
        let db = Db::open(&temp_dir("set-layers")).unwrap();
        let k = "bot.max_steps";
        assert_eq!(
            db.get_setting(k, bot(1)).await.unwrap(),
            (json!(8000), Source::Builtin)
        );
        db.set_setting(k, Target::Default, json!(500), "t")
            .await
            .unwrap();
        assert_eq!(
            db.get_setting(k, bot(1)).await.unwrap(),
            (json!(500), Source::Default)
        );
        db.set_setting(k, Target::Bot(1), json!(20), "t")
            .await
            .unwrap();
        assert_eq!(
            db.get_setting(k, bot(1)).await.unwrap(),
            (json!(20), Source::Bot)
        );
        assert_eq!(
            db.get_setting(k, bot(2)).await.unwrap(),
            (json!(500), Source::Default)
        );
        let dev = ViewCtx {
            bot: None,
            device: Some("d1".into()),
        };
        let t = "appearance.theme";
        db.set_setting(t, Target::System, json!("dark"), "t")
            .await
            .unwrap();
        assert_eq!(
            db.get_setting(t, dev.clone()).await.unwrap(),
            (json!("dark"), Source::System)
        );
        db.set_setting(t, Target::Device("d1".into()), json!("light"), "t")
            .await
            .unwrap();
        assert_eq!(
            db.get_setting(t, dev).await.unwrap(),
            (json!("light"), Source::Device)
        );
    }

    #[tokio::test]
    async fn out_of_range_is_refused() {
        let db = Db::open(&temp_dir("set-refuse")).unwrap();
        let err = db
            .set_setting("server.port", Target::System, json!(80), "t")
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "超出範圍：1024～65535");
        let bad_target = db
            .set_setting("server.port", Target::Bot(1), json!(8080), "t")
            .await;
        assert!(matches!(bad_target, Err(Error::BadTarget(_))));
        let got = db
            .get_setting("server.port", ViewCtx::default())
            .await
            .unwrap();
        assert_eq!(got, (json!(7700), Source::Builtin));
        let conn = rusqlite::Connection::open(db.path()).unwrap();
        let n: i64 = conn
            .query_row("SELECT count(*) FROM settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
}

mod settings_log {
    use super::temp_dir;
    use crate::{Db, Source, Target, ViewCtx};
    use serde_json::{Value, json};

    #[tokio::test]
    async fn change_is_logged_and_revertible() {
        let db = Db::open(&temp_dir("set-log")).unwrap();
        let k = "bot.max_steps";
        let first = db
            .set_setting(k, Target::Bot(7), json!(30), "alice")
            .await
            .unwrap();
        let second = db
            .set_setting(k, Target::Bot(7), json!(40), "bob")
            .await
            .unwrap();
        let events = db.read_since(0, 10).await.unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].data.kind, "setting.changed");
        assert_eq!(events[1].data.actor, "bob");
        let body: Value = serde_json::from_str(&events[1].data.body).unwrap();
        assert_eq!(body["before"], json!(30));
        assert_eq!(body["after"], json!(40));
        assert_eq!(body["scope"], json!("bot"));
        assert_eq!(body["owner"], json!("7"));
        let ctx = ViewCtx {
            bot: Some(7),
            device: None,
        };
        db.revert_setting(second, "carol").await.unwrap();
        assert_eq!(
            db.get_setting(k, ctx.clone()).await.unwrap(),
            (json!(30), Source::Bot)
        );
        // Reverting the first change (before = null) removes the row again.
        db.revert_setting(first, "carol").await.unwrap();
        assert_eq!(
            db.get_setting(k, ctx.clone()).await.unwrap(),
            (json!(8000), Source::Builtin)
        );
        // Reset of a missing row logs nothing; reset of a present row does.
        assert_eq!(
            db.reset_setting(k, Target::Bot(7), "x").await.unwrap(),
            None
        );
        db.set_setting(k, Target::Bot(7), json!(5), "x")
            .await
            .unwrap();
        assert!(
            db.reset_setting(k, Target::Bot(7), "x")
                .await
                .unwrap()
                .is_some()
        );
        let last = db.read_since(0, 100).await.unwrap().pop().unwrap();
        let body: Value = serde_json::from_str(&last.data.body).unwrap();
        assert_eq!(
            (body["before"].clone(), body["after"].clone()),
            (json!(5), Value::Null)
        );
        assert!(db.revert_setting(9999, "x").await.is_err());
    }
}

#[tokio::test]
async fn password_is_set_once_and_devices_can_be_revoked() {
    let db = Db::open(&temp_dir("auth")).unwrap();
    assert_eq!(db.password_hash().await.unwrap(), None);
    assert!(db.set_password_hash_if_unset("h1".into()).await.unwrap());
    assert!(!db.set_password_hash_if_unset("h2".into()).await.unwrap());
    assert_eq!(db.password_hash().await.unwrap().as_deref(), Some("h1"));

    db.create_device("d1".into(), "phone".into(), "ua".into(), "t1".into())
        .await
        .unwrap();
    let d = db.device_by_token("t1").await.unwrap().unwrap();
    assert_eq!((d.id.as_str(), d.name.as_str()), ("d1", "phone"));
    assert_eq!(db.list_devices().await.unwrap().len(), 1);
    assert!(db.revoke_device("d1").await.unwrap());
    assert!(!db.revoke_device("d1").await.unwrap());
    assert!(db.device_by_token("t1").await.unwrap().is_none());
    assert!(db.list_devices().await.unwrap().is_empty());
}
