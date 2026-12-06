//! Tests of what happens around an update: the daily check, telling how it
//! went after the start, and going back when the new program cannot start.

use std::path::Path;

use anybot_flows::OtherJob;
use anybot_store::Target;
use anybot_update::test_support::FakeServer;
use anybot_update::{CURRENT, Pending};
use serde_json::json;

use super::*;
use crate::test_support::temp_db;

async fn kinds(db: &Db) -> Vec<String> {
    let all = db.read_since(0, 1000).await.unwrap();
    all.into_iter().map(|e| e.data.kind).collect()
}

// FR-set-26
#[tokio::test]
async fn the_daily_check_runs_only_when_turned_on_and_a_source_is_set() {
    let db = temp_db("update-daily");
    let job = DailyCheck { db: db.clone() };
    assert!(job.rule().await.is_none());
    let srv = FakeServer::start().await.unwrap();
    srv.publish("9.9.9", &[]);
    db.set_setting("update.source", Target::System, json!(srv.base), "t")
        .await
        .unwrap();
    let rule = job.rule().await.unwrap();
    assert_eq!(serde_json::to_value(&rule).unwrap()["time"], "04:30");
    job.run().await;
    let s = status(&db).await;
    assert_eq!(s["checked"]["latest"], "9.9.9");
    assert_eq!(s["checked"]["auto"], true);
    db.set_setting("update.auto_check", Target::System, json!(false), "t")
        .await
        .unwrap();
    assert!(job.rule().await.is_none());
}

// FR-set-26
#[tokio::test]
async fn after_the_start_the_update_is_written_down_once() {
    let db = temp_db("update-after");
    let updates = updates_dir(&db);
    let p = Pending {
        from: "0.0.1".into(),
        to: CURRENT.into(),
        backup: None,
    };
    anybot_update::write_pending(&updates, &p).unwrap();
    after_start(&db).await;
    after_start(&db).await;
    let k = kinds(&db).await;
    assert_eq!(k.iter().filter(|k| *k == "update.done").count(), 1);
    assert_eq!(status(&db).await["last"]["to"], CURRENT);
    let f = anybot_update::Failed {
        from: CURRENT.into(),
        to: "9.9.9".into(),
        why: "cannot open the database".into(),
    };
    anybot_update::write_failed(&updates, &f).unwrap();
    after_start(&db).await;
    let last = status(&db).await["last"].clone();
    assert_eq!(last["kind"], "update.failed");
    assert_eq!(last["why"], "cannot open the database");
}

// FR-set-26
#[tokio::test]
async fn a_new_program_that_cannot_start_goes_back_to_the_one_before_and_its_backup() {
    let db = temp_db("update-backout");
    let dir = db.data_dir();
    let updates = updates_dir(&db);
    let exe = dir.join("anybot");
    std::fs::write(&exe, "old").unwrap();
    let new = dir.join("new");
    std::fs::write(&new, "new").unwrap();
    anybot_update::replace_exe(&exe, &new, &updates).unwrap();
    let made = crate::backup::back_up(&db, false).await.unwrap();
    // nothing pending: nothing to go back to
    assert!(!back_out(&dir, &exe, "x"));
    let p = Pending {
        from: "0.0.1".into(),
        to: CURRENT.into(),
        backup: Some(made.info.path.display().to_string()),
    };
    anybot_update::write_pending(&updates, &p).unwrap();
    assert!(back_out(&dir, &exe, "cannot listen"));
    assert_eq!(std::fs::read_to_string(&exe).unwrap(), "old");
    // the backup from before the update goes back in at the next start
    assert!(dir.join(anybot_store::RESTORE_DIR).join("ready").exists());
    assert!(anybot_update::read_pending(&updates).is_none());
    let f = anybot_update::take_failed(&updates).unwrap();
    assert_eq!(f.why, "cannot listen");
    // a pending update of another version is not this program's to undo
    let other = Pending {
        to: "9.9.9".into(),
        ..p
    };
    anybot_update::write_pending(&updates, &other).unwrap();
    assert!(!back_out(&dir, Path::new("/nowhere"), "x"));
}
