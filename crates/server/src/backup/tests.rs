//! Tests of the daily backup job, names and days.

use anybot_flows::OtherJob;
use anybot_store::Target;
use serde_json::json;

use super::*;
use crate::test_support::temp_db;

// FR-set-22: the job follows the settings: on at 04:00 by default, a new time, off
#[tokio::test]
async fn the_daily_job_follows_the_settings() {
    let db = temp_db("backup-daily");
    let job = Daily { db: db.clone() };
    let rule = serde_json::to_value(job.rule().await.unwrap()).unwrap();
    assert_eq!(rule["time"], "04:00");
    assert_eq!(rule["freq"], "days");
    db.set_setting("backup.time", Target::System, json!("23:30"), "test")
        .await
        .unwrap();
    let rule = serde_json::to_value(job.rule().await.unwrap()).unwrap();
    assert_eq!(rule["time"], "23:30");
    db.set_setting("backup.auto", Target::System, json!(false), "test")
        .await
        .unwrap();
    assert!(job.rule().await.is_none());
    // running it makes a backup marked as automatic
    job.run().await;
    let last = last_run(&db).await;
    assert_eq!(last["ok"], true);
    assert_eq!(last["detail"]["auto"], true);
    assert_eq!(all_backups(&db).await.len(), 1);
}

// FR-set-22: nowhere to write: the run is logged as failed
#[tokio::test]
async fn a_backup_that_cannot_be_made_anywhere_is_logged() {
    let db = temp_db("backup-nowhere");
    std::fs::write(default_dir(&db), b"in the way").unwrap();
    assert!(back_up(&db, false).await.is_err());
    let last = last_run(&db).await;
    assert_eq!(last["ok"], false);
    assert!(
        last["detail"]["why"]
            .as_str()
            .is_some_and(|w| !w.is_empty())
    );
}

#[test]
fn names_sort_by_time_and_days_follow_the_calendar() {
    let a = file_name(1_796_601_600_000);
    let b = file_name(1_796_601_600_000 + 61_000);
    assert!(a < b, "{a} {b}");
    assert!(
        a.starts_with("anybot-2026-12-") && a.ends_with(".db"),
        "{a}"
    );
    let day = local_day(1_796_601_600_000);
    assert_eq!(local_day(1_796_601_600_000 + 86_400_000), day + 1);
    assert!((20_000..30_000).contains(&day));
}
