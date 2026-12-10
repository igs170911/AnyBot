//! Tests of the background job table.

use serde_json::json;

use crate::test_support::temp_dir;
use crate::{Db, NewEvent};

fn paused_event(flow: i64, paused: bool) -> NewEvent {
    let body = json!({ "flow_id": flow, "paused": paused });
    NewEvent::new("flow.schedule", "user", body.to_string())
}

// FR-sch-4: the next time is kept across a restart
#[tokio::test]
async fn a_job_keeps_its_next_time_and_rule_across_a_restart() {
    let dir = temp_dir("jobs-keep");
    {
        let db = Db::open(&dir).unwrap();
        db.set_job("flow", 7, r#"{"freq":"days"}"#, 1_000, Some(5_000))
            .await
            .unwrap();
        db.job_came("flow", 7, 5_000, Some(9_000)).await.unwrap();
    }
    let db = Db::open(&dir).unwrap();
    let j = db.job("flow", 7).await.unwrap().unwrap();
    assert_eq!(
        (j.anchor_ms, j.next_ms, j.last_ms),
        (1_000, Some(9_000), Some(5_000))
    );
    assert_eq!(db.jobs("flow").await.unwrap().len(), 1);
    db.set_job("backup", 0, "{}", 1, None).await.unwrap();
    let kinds: Vec<String> = db
        .all_jobs()
        .await
        .unwrap()
        .into_iter()
        .map(|j| j.kind)
        .collect();
    assert_eq!(kinds, ["backup", "flow"], "every kind, by kind");
    db.drop_job("flow", 7).await.unwrap();
    assert!(db.job("flow", 7).await.unwrap().is_none());
}

// FR-sch-9, FR-sch-10
#[tokio::test]
async fn failures_in_a_row_pausing_and_going_on() {
    let db = Db::open(&temp_dir("jobs-pause")).unwrap();
    db.set_job("flow", 3, "{}", 0, Some(100)).await.unwrap();
    assert_eq!(db.job_ended("flow", 3, true).await.unwrap(), 1);
    assert_eq!(db.job_ended("flow", 3, true).await.unwrap(), 2);
    assert!(
        db.pause_job("flow", 3, "why", paused_event(3, true))
            .await
            .unwrap()
    );
    assert!(
        !db.pause_job("flow", 3, "again", paused_event(3, true))
            .await
            .unwrap()
    );
    let j = db.job("flow", 3).await.unwrap().unwrap();
    assert!(j.paused_ms.is_some());
    assert_eq!((j.paused_why.as_str(), j.fails), ("why", 2));
    // setting the rule again keeps the pause
    db.set_job("flow", 3, "{}", 0, Some(100)).await.unwrap();
    assert!(
        db.job("flow", 3)
            .await
            .unwrap()
            .unwrap()
            .paused_ms
            .is_some()
    );
    assert!(
        db.resume_job("flow", 3, Some(500), paused_event(3, false))
            .await
            .unwrap()
    );
    let j = db.job("flow", 3).await.unwrap().unwrap();
    assert_eq!((j.paused_ms, j.fails, j.next_ms), (None, 0, Some(500)));
    assert_eq!(db.job_ended("flow", 3, true).await.unwrap(), 1);
    assert_eq!(db.job_ended("flow", 3, false).await.unwrap(), 0);
    let kinds: Vec<String> = db
        .read_since(0, 50)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.data.kind)
        .collect();
    assert_eq!(kinds, ["flow.schedule", "flow.schedule"]);
}

// FR-sch-17: a run marked unchanged
#[tokio::test]
async fn a_run_is_marked_unchanged() {
    let db = Db::open(&temp_dir("jobs-unchanged")).unwrap();
    let body = json!({ "flow_id": 1, "state": "running", "by": "schedule" });
    let run = db
        .append(NewEvent::new("flow.run", "flow", body.to_string()))
        .await
        .unwrap() as i64;
    let done = json!({ "run_id": run, "flow_id": 1, "state": "done", "unchanged": true });
    db.append(NewEvent::new("flow.run", "flow", done.to_string()))
        .await
        .unwrap();
    let r = db.flow_run(run).await.unwrap().unwrap();
    assert!(r.unchanged);
    assert_eq!(r.state, "done");
}
