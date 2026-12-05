//! Tests of what the calendar reads: runs and missed times in a stretch.

use serde_json::{Value, json};

use crate::test_support::temp_dir;
use crate::{Db, NewEvent};

async fn ev(db: &Db, kind: &str, body: Value) -> i64 {
    db.append(NewEvent::new(kind, "flow", body.to_string()))
        .await
        .unwrap() as i64
}

// FR-sch-15
#[tokio::test]
async fn runs_of_a_stretch_come_with_their_first_conversation() {
    let db = Db::open(&temp_dir("flow-calendar")).unwrap();
    let run = ev(
        &db,
        "flow.run",
        json!({ "flow_id": 7, "state": "running", "by": "schedule" }),
    )
    .await;
    ev(
        &db,
        "flow.step",
        json!({ "run_id": run, "node": 3, "state": "running", "thread_id": 42 }),
    )
    .await;
    ev(
        &db,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "running", "thread_id": 41 }),
    )
    .await;
    ev(
        &db,
        "flow.run",
        json!({ "flow_id": 8, "state": "running", "by": "manual" }),
    )
    .await;
    let got = db.calendar_runs(&[7], 0, i64::MAX).await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].run.by, "schedule");
    assert_eq!(got[0].thread_id, Some(41));
    assert!(!got[0].unverified);
    assert!(db.calendar_runs(&[7], 0, 1).await.unwrap().is_empty());
    assert!(db.calendar_runs(&[], 0, i64::MAX).await.unwrap().is_empty());
}

// FR-sch-8, FR-sch-14
#[tokio::test]
async fn missed_times_inside_the_stretch_only() {
    let db = Db::open(&temp_dir("flow-calendar-missed")).unwrap();
    ev(
        &db,
        "flow.missed",
        json!({ "flow_id": 7, "times": [100, 200, 300], "count": 3 }),
    )
    .await;
    ev(
        &db,
        "flow.missed",
        json!({ "flow_id": 9, "times": [150], "count": 1 }),
    )
    .await;
    let got = db.calendar_missed(&[7], 150, 250).await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].times, vec![200]);
    let got = db.calendar_missed(&[7], 0, 250).await.unwrap();
    assert_eq!(got[0].times, vec![100, 200]);
    assert!(
        db.calendar_missed(&[7], i64::MAX - 1, i64::MAX)
            .await
            .unwrap()
            .is_empty()
    );
}

// FR-sch-16
#[tokio::test]
async fn a_run_whose_bot_changed_something_unchecked_is_marked() {
    let db = Db::open(&temp_dir("flow-calendar-unverified")).unwrap();
    let run = ev(
        &db,
        "flow.run",
        json!({ "flow_id": 7, "state": "running", "by": "schedule" }),
    )
    .await;
    ev(
        &db,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "running", "thread_id": 41 }),
    )
    .await;
    let mut other = NewEvent::new("turn.note", "bot", json!({ "text": "別的" }).to_string());
    other.thread_id = Some(41);
    db.append(other).await.unwrap();
    assert!(!db.calendar_runs(&[7], 0, i64::MAX).await.unwrap()[0].unverified);
    let text = r#"@i18n:{"code":"rule_unverified","params":{}}"#;
    let mut note = NewEvent::new("turn.note", "bot", json!({ "text": text }).to_string());
    note.thread_id = Some(41);
    db.append(note).await.unwrap();
    assert!(db.calendar_runs(&[7], 0, i64::MAX).await.unwrap()[0].unverified);
}
