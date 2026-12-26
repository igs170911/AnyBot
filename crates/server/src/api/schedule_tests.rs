//! Tests of the calendar API: what ran, what comes next,
//! and the form's 「下次：…」.

use std::time::Instant;

use axum::http::StatusCode;
use serde_json::json;

use super::super::flow_runs::tests::{bot, flow, settled};
use super::super::flow_schedule::tests::{scheduled, with_state};
use crate::test_support::Client;

const DAY: i64 = 24 * 3_600_000;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

async fn week(c: &mut Client, from: i64) -> serde_json::Value {
    let r = c
        .get(&format!("/api/schedule?from={from}&to={}", from + 7 * DAY))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    r.json
}

// FR-sch-15, FR-sch-14, FR-sch-12
#[tokio::test]
async fn the_calendar_lists_what_ran_and_what_comes() {
    let (mut c, _) = with_state("schedule_calendar").await;
    let b = bot(&mut c, "研究助理").await;
    let id = flow(&mut c, scheduled(b, "查競品價格")).await;
    let manual = flow(&mut c, json!({ "nodes": [{ "id": 1, "type": "trigger" }] })).await;
    let start = now() - DAY;

    let w = week(&mut c, start).await;
    let s = &w["schedules"].as_array().unwrap();
    assert_eq!(s.len(), 1, "a manual workflow is not on the calendar: {w}");
    assert_eq!(s[0]["id"], id);
    assert_eq!(s[0]["bot"], b);
    assert_eq!(s[0]["task"], "查競品價格");
    assert_eq!(s[0]["rule"]["freq"], "days");
    let planned = s[0]["planned"].as_array().unwrap();
    assert!(
        (6..=7).contains(&planned.len()),
        "daily for the six days to come: {planned:?}"
    );
    assert!(planned.iter().all(|t| t.as_i64().unwrap() > now() - 1000));
    assert!(s[0]["next_ms"].as_i64().unwrap() > 0);

    c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    settled(&mut c, id, 30).await;
    let w = week(&mut c, start).await;
    assert_eq!(w["runs"][0]["by"], "manual", "{w}");
    assert_eq!(w["runs"][0]["flow_id"], id);
    assert!(w["runs"][0]["thread_id"].as_i64().is_some(), "{w}");
    assert!(w.get("missed").is_none(), "no missed times any more: {w}");
    assert_ne!(w["runs"][0]["flow_id"], manual);

    c.post(&format!("/api/flows/{id}/pause"), json!({})).await;
    let w = week(&mut c, start).await;
    assert_eq!(w["schedules"][0]["paused"], true);
    assert!(
        !w["schedules"][0]["planned"].as_array().unwrap().is_empty(),
        "paused ones show grey"
    );

    let r = c
        .get(&format!(
            "/api/schedule?from={start}&to={}",
            start + 90 * DAY
        ))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "schedule_bad_span");
}

#[tokio::test]
async fn a_schedule_names_every_bot_that_takes_part_once() {
    let (mut c, _) = with_state("schedule_bots").await;
    let a = bot(&mut c, "研究助理").await;
    let b = bot(&mut c, "寫手").await;
    let mut g = scheduled(a, "查競品價格");
    let nodes = g["nodes"].as_array_mut().unwrap();
    for (id, who) in [(3, b), (4, a)] {
        nodes.push(json!({ "id": id, "type": "bot", "bot": who, "task": "接著做" }));
    }
    let edges = g["edges"].as_array_mut().unwrap();
    edges.push(json!({ "from": 2, "to": 3 }));
    edges.push(json!({ "from": 3, "to": 4 }));
    flow(&mut c, g).await;
    let w = week(&mut c, now()).await;
    assert_eq!(w["schedules"][0]["bot"], a, "{w}");
    assert_eq!(w["schedules"][0]["bots"], json!([a, b]));
    assert_eq!(w["schedules"][0]["task"], "查競品價格");
}

// FR-sch-18
#[tokio::test]
async fn the_form_learns_the_next_time_or_what_is_wrong() {
    let (mut c, _) = with_state("schedule_next").await;
    let r = c
        .post(
            "/api/schedule/next",
            json!({ "rule": { "freq": "weeks", "days": ["mo", "th"], "time": "09:00" } }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let next = r.json["next_ms"].as_i64().unwrap();
    assert!(next > now() && next < now() + 7 * DAY);
    let r = c
        .post(
            "/api/schedule/next",
            json!({ "rule": { "freq": "weeks", "time": "09:00" } }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "flow_rule_no_days");
    let r = c
        .post(
            "/api/schedule/next",
            json!({ "rule": { "freq": "minutes", "every": 1 } }),
        )
        .await;
    assert_eq!(r.json["code"], "flow_rule_too_often");
    assert_eq!(r.json["params"]["n"], "5");
    let r = c
        .post(
            "/api/schedule/next",
            json!({ "rule": { "freq": "once", "date": "2020-01-01", "time": "09:00" } }),
        )
        .await;
    assert_eq!(r.json["code"], "flow_rule_never");
}

// NFR-sch-4
#[tokio::test]
async fn a_month_of_a_hundred_schedules_reads_quickly() {
    let (mut c, _) = with_state("schedule_hundred").await;
    let b = bot(&mut c, "研究助理").await;
    for i in 0..100 {
        flow(&mut c, scheduled(b, &format!("第 {i} 件"))).await;
    }
    let from = now();
    let at = Instant::now();
    let r = c
        .get(&format!("/api/schedule?from={from}&to={}", from + 42 * DAY))
        .await;
    let took = at.elapsed().as_millis();
    assert_eq!(r.json["schedules"].as_array().unwrap().len(), 100);
    assert!(took <= 300, "a month of 100 schedules took {took} ms");
}

// FR-sch-5
#[tokio::test]
async fn threads_of_a_schedule_are_kept_apart_from_the_others() {
    let (mut c, state) = with_state("schedule_threads").await;
    let b = bot(&mut c, "研究助理").await;
    let id = flow(&mut c, scheduled(b, "查競品價格")).await;
    super::super::schedule_timer(&state).sync().await.unwrap();
    c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    settled(&mut c, id, 30).await;
    c.post(&format!("/api/bots/{b}/threads"), json!({})).await;
    let list = |q: &str| format!("/api/bots/{b}/threads?{q}");
    let only = c.get(&list("scheduled=true")).await.json;
    assert_eq!(only["threads"].as_array().unwrap().len(), 1, "{only}");
    let title = only["threads"][0]["title"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(title.contains("晨報"), "{title}");
    let rest = c.get(&list("scheduled=false")).await.json;
    assert!(
        rest["threads"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["title"] != title),
        "{rest}"
    );
    let all = c.get(&list("")).await.json;
    assert!(all["threads"].as_array().unwrap().len() >= 2, "{all}");
}

// FR-sch-13, FR-sch-20
#[tokio::test]
async fn a_schedule_every_five_minutes_is_listed_once_a_day_with_a_count() {
    let (mut c, _) = with_state("schedule_often").await;
    let b = bot(&mut c, "研究助理").await;
    let mut g = scheduled(b, "巡檢");
    g["nodes"][0]["rule"] = json!({ "freq": "minutes", "every": 5 });
    flow(&mut c, g).await;
    let from = now();
    let r = c
        .get(&format!("/api/schedule?from={from}&to={}", from + 10 * DAY))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let s = &r.json["schedules"][0];
    assert!(s["planned"].as_array().unwrap().is_empty(), "{s}");
    let days = s["planned_days"].as_array().unwrap();
    assert!(
        (10..=11).contains(&days.len()),
        "ten days covered: {}",
        days.len()
    );
    let total: i64 = days.iter().map(|d| d["count"].as_i64().unwrap()).sum();
    assert!(
        (2879..=2881).contains(&total),
        "none of the times are lost: {total}"
    );
}
