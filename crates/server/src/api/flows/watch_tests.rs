//! A workflow that watches a page, over HTTP. (Reading and comparing pages
//! are tested in `anybot-browser` and `anybot-flows`.)

use anybot_store::FlowWatch;
use axum::http::StatusCode;
use serde_json::{Value, json};

use super::super::flow_runs::tests::flow;
use super::super::flows::tests::login;

fn graph(url: &str) -> Value {
    json!({ "nodes": [
        { "id": 1, "type": "trigger", "on": "watch", "watch": { "url": url, "words": "NT$" },
          "rule": { "freq": "minutes", "every": 60 } },
        { "id": 2, "type": "approve", "prompt": "看一下？" }
    ], "edges": [{ "from": 1, "to": 2 }] })
}

#[tokio::test]
async fn a_watching_workflow_is_saved_and_tells_its_last_look() {
    let mut c = login("watch_saved").await;
    let id = flow(&mut c, graph("https://shop.example/lamp")).await;
    let list = c.get("/api/flows?trigger=watch").await;
    assert_eq!(list.json["flows"][0]["trigger_kind"], "watch");
    // the calendar lists times things run, not every look
    let day = c.get("/api/schedule?from=0&to=1000").await;
    assert_eq!(day.json["schedules"], json!([]), "{}", day.json);
    let none = c.get(&format!("/api/flows/{id}/watch")).await;
    assert!(none.json["last"].is_null());
    let row = FlowWatch {
        flow_id: id,
        url: "https://shop.example/lamp".into(),
        words: "NT$".into(),
        checked_ms: 5,
        ..FlowWatch::default()
    };
    c.db.set_flow_watch(row).await.unwrap();
    let one = c.get(&format!("/api/flows/{id}/watch")).await;
    assert_eq!(one.json["last"]["checked_ms"], 5);
    let often = json!({ "name": "x", "graph": { "nodes": [
        { "id": 1, "type": "trigger", "on": "watch", "rule": { "freq": "minutes", "every": 5 } }
    ] } });
    let r = c.post("/api/flows", often).await;
    assert_eq!(r.json["code"], "flow_rule_too_often", "{}", r.json);
}

#[tokio::test]
async fn looking_now_says_why_a_page_cannot_be_read() {
    let mut c = login("watch_look").await;
    for url in ["", "ftp://a.com", "http://127.0.0.1:1/"] {
        let r = c.post("/api/flows/watch/look", json!({ "url": url })).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{url}");
        assert_eq!(r.json["code"], "flow_page_unreachable", "{url}");
    }
}
