//! Property tests for the fixed restore bugs (#689).

use super::{KEEP_SETTINGS, stage_restore};
use crate::test_support::temp_dir;
use crate::{Db, Target, ViewCtx};
use proptest::prelude::*;
use serde_json::{Value, json};

/// One value for each of the keys, `None` when it was never set.
type Values = [Option<Value>; 4];

fn values() -> impl Strategy<Value = Values> {
    (
        proptest::option::of(1024u32..60000),
        proptest::option::of(prop_oneof![Just("127.0.0.1"), Just("0.0.0.0")]),
        proptest::option::of(any::<bool>()),
        proptest::option::of(prop_oneof![Just("01:00"), Just("03:30"), Just("23:59")]),
    )
        .prop_map(|(p, b, h, t)| {
            [
                p.map(|p| json!(p)),
                b.map(|b| json!(b)),
                h.map(|h| json!(h)),
                t.map(|t| json!(t)),
            ]
        })
}

const KEYS: [&str; 4] = ["server.port", "server.bind", "server.https", "backup.time"];

async fn put(db: &Db, v: &Values) {
    for (k, v) in KEYS.iter().zip(v) {
        if let Some(v) = v {
            db.set_setting(k, Target::System, v.clone(), "t")
                .await
                .unwrap();
        }
    }
}

async fn read(db: &Db) -> Vec<Value> {
    let mut out = Vec::new();
    for k in KEYS {
        out.push(db.get_setting(k, ViewCtx::default()).await.unwrap().0);
    }
    out
}

// bug: 263751b8
#[test]
fn a_restore_keeps_this_computers_connection_settings_and_takes_the_rest_from_the_backup() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let n = std::cell::Cell::new(0u32);
    proptest!(ProptestConfig::with_cases(12), |(theirs in values(), mine in values())| {
        n.set(n.get() + 1);
        let (a, b) = (temp_dir(&format!("restore-prop-a{}", n.get())), temp_dir(&format!("restore-prop-b{}", n.get())));
        let (backup_view, own_view, after) = rt.block_on(async {
            let db_a = Db::open(&a).unwrap();
            put(&db_a, &theirs).await;
            let made = db_a.backup_into(&a.join("backups"), "a.db").await.unwrap();
            let backup_view = read(&db_a).await;
            let db_b = Db::open(&b).unwrap();
            put(&db_b, &mine).await;
            let own_view = read(&db_b).await;
            stage_restore(&b, &made.info.path, None).unwrap();
            drop(db_b);
            let after = read(&Db::open(&b).unwrap()).await;
            (backup_view, own_view, after)
        });
        for (i, key) in KEYS.iter().enumerate() {
            if KEEP_SETTINGS.contains(key) {
                prop_assert_eq!(&after[i], &own_view[i], "{} must stay as this computer has it", key);
            } else {
                prop_assert_eq!(&after[i], &backup_view[i], "{} comes from the backup", key);
            }
        }
    });
}
