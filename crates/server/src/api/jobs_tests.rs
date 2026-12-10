//! Tests of the job table report.

use axum::http::StatusCode;
use serde_json::json;

use super::super::flow_runs::tests::{bot, flow};
use super::super::flow_schedule::tests::{scheduled, with_state};

// ARCH-8
#[tokio::test]
async fn the_job_table_lists_each_job_with_its_next_time_and_last_result() {
    let (mut c, state) = with_state("jobs_report").await;
    let b = bot(&mut c, "研究助理").await;
    let id = flow(&mut c, scheduled(b, "晨報")).await;
    // the timer writes a workflow's row when it syncs
    state
        .db()
        .set_job("flow", id, r#"{"freq":"days"}"#, 1, Some(7_000))
        .await
        .unwrap();
    state
        .db()
        .set_job("backup", 0, "{}", 1, Some(9_000))
        .await
        .unwrap();
    state
        .db()
        .job_came("backup", 0, 5_000, Some(9_000))
        .await
        .unwrap();
    state.db().job_ended("backup", 0, true).await.unwrap();

    let r = c.get("/api/system/jobs").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let jobs = r.json["jobs"].as_array().unwrap();
    let backup = jobs.iter().find(|j| j["kind"] == "backup").unwrap();
    assert_eq!(
        (
            backup["next_ms"].clone(),
            backup["last_ms"].clone(),
            backup["fails"].clone()
        ),
        (json!(9_000), json!(5_000), json!(1))
    );
    let wf = jobs.iter().find(|j| j["kind"] == "flow").unwrap();
    assert_eq!(
        (wf["ref_id"].clone(), wf["name"].clone()),
        (json!(id), json!("晨報"))
    );
    assert_eq!(wf["paused"], false);
    assert_eq!(wf["next_ms"], 7_000);

    let mut stranger = c.another();
    assert_eq!(
        stranger.get("/api/system/jobs").await.status,
        StatusCode::UNAUTHORIZED
    );
}
