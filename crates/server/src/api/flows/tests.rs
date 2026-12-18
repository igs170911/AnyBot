//! Tests of the workflow API: pictures, rules, versions.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::test_support::Client;

pub(crate) async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

pub(crate) async fn put(c: &mut Client, path: &str, body: Value) -> crate::test_support::Reply {
    c.send(Method::PUT, path, Some(body), &[]).await
}

fn trigger() -> Value {
    json!({ "id": 1, "type": "trigger" })
}

// FR-wf-4, FR-wf-11
#[tokio::test]
async fn a_workflow_is_made_with_its_trigger_and_a_bad_picture_is_refused() {
    let mut c = login("flows_api_rules").await;
    let r = c.post("/api/flows", json!({ "name": "晨報" })).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let id = r.json["id"].as_i64().unwrap();
    assert_eq!(r.json["graph"]["nodes"][0]["type"], "trigger");
    let url = format!("/api/flows/{id}");
    let circle = json!({ "nodes": [trigger(), { "id": 2, "type": "prompt" }, { "id": 3, "type": "prompt" }],
                         "edges": [{ "from": 1, "to": 2 }, { "from": 2, "to": 3 }, { "from": 3, "to": 2 }] });
    let r = put(&mut c, &url, json!({ "name": "晨報", "graph": circle })).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("flow_line_circle"))
    );
    let two = json!({ "nodes": [trigger(), { "id": 2, "type": "trigger" }] });
    let r = put(&mut c, &url, json!({ "name": "晨報", "graph": two })).await;
    assert_eq!(r.json["code"], "flow_two_triggers");
    let lost = json!({ "nodes": [trigger()], "edges": [{ "from": 1, "to": 9 }] });
    let r = put(&mut c, &url, json!({ "name": "晨報", "graph": lost })).await;
    assert_eq!(
        (r.json["code"].as_str(), r.json["params"]["id"].as_str()),
        (Some("flow_no_such_card"), Some("9"))
    );
    let r = put(
        &mut c,
        &url,
        json!({ "name": "晨報", "graph": { "nodes": "x" } }),
    )
    .await;
    assert_eq!(r.json["code"], "flow_bad_graph");
    let r = put(&mut c, &url, json!({ "name": " ", "graph": null })).await;
    assert_eq!(r.json["code"], "flow_bad_name");
    let good = json!({ "nodes": [trigger(), { "id": 2, "type": "prompt", "text": "hi", "x": 5, "y": 9 }],
                       "edges": [{ "from": 1, "to": 2 }], "notes": [{ "id": 3, "kind": "sticky", "text": "週末改十點" }] });
    let r = put(&mut c, &url, json!({ "name": "早報", "graph": good })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let back = c.get(&url).await.json;
    assert_eq!(
        (
            back["name"].as_str(),
            back["graph"]["notes"][0]["text"].as_str()
        ),
        (Some("早報"), Some("週末改十點"))
    );
    assert_eq!(
        c.get("/api/flows").await.json["flows"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        c.send(Method::DELETE, &url, None, &[]).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(c.get(&url).await.json["code"], "flow_not_found");
    // 「已刪除　復原」 brings it back
    let back = c.post(&format!("{url}/restore"), json!({})).await;
    assert_eq!(
        (back.status, back.json["name"].as_str()),
        (StatusCode::OK, Some("早報"))
    );
    assert_eq!(c.get(&url).await.status, StatusCode::OK);
    let again = c.post(&format!("{url}/restore"), json!({})).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
}

// FR-wf-24
#[tokio::test]
async fn versions_are_kept_listed_and_restored() {
    let mut c = login("flows_api_versions").await;
    let id = c.post("/api/flows", json!({ "name": "w" })).await.json["id"]
        .as_i64()
        .unwrap();
    let vurl = format!("/api/flows/{id}/versions");
    let v1 = c.post(&vurl, json!({ "reason": "idle" })).await.json["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        c.post(&vurl, json!({ "reason": "nope" })).await.json["code"],
        "flow_bad_reason"
    );
    put(
        &mut c,
        &format!("/api/flows/{id}"),
        json!({ "name": "w2", "graph": null }),
    )
    .await;
    c.post(&vurl, json!({ "reason": "closed" })).await;
    let list = c.get(&vurl).await.json;
    assert_eq!(list["versions"].as_array().unwrap().len(), 2);
    put(
        &mut c,
        &format!("/api/flows/{id}"),
        json!({ "name": "w3", "graph": null }),
    )
    .await;
    let r = c.post(&format!("{vurl}/{v1}/restore"), json!({})).await;
    assert_eq!(r.json["name"], "w");
    assert_eq!(c.get(&vurl).await.json["versions"][0]["reason"], "restore");
    assert_eq!(
        c.get("/api/flows/99/versions").await.status,
        StatusCode::NOT_FOUND
    );
}

fn bot_flow_graph(bot: i64, on: &str) -> Value {
    let trig = if on == "schedule" {
        json!({ "id": 1, "type": "trigger", "on": "schedule", "rule": { "freq": "days", "time": "09:00" } })
    } else {
        json!({ "id": 1, "type": "trigger", "on": on })
    };
    json!({
        "nodes": [trig, { "id": 2, "type": "bot", "bot": bot, "task": "run", "files": false }],
        "edges": [{ "from": 1, "to": 2 }],
        "notes": []
    })
}

#[tokio::test]
async fn list_flows_supports_bot_filter_trigger_search_and_pagination() {
    let mut c = login("flows_api_list_filter").await;
    let no_bot_flow = json!({
        "nodes": [trigger(), { "id": 2, "type": "prompt", "text": "only prompt" }],
        "edges": [{ "from": 1, "to": 2 }],
        "notes": []
    });

    for (name, graph) in [
        ("Alpha Morning", bot_flow_graph(10, "schedule")),
        ("Alpha Webhook", bot_flow_graph(10, "webhook")),
        ("Beta Report", bot_flow_graph(20, "manual")),
        ("Plain Prompt", no_bot_flow),
    ] {
        let r = c
            .post("/api/flows", json!({ "name": name, "graph": graph }))
            .await;
        assert_eq!(r.status, StatusCode::CREATED);
    }

    let all = c.get("/api/flows").await.json;
    assert_eq!(all["total"], 4);
    assert_eq!(all["all_total"], 4);
    assert_eq!(all["bot_counts"]["10"], 2);
    assert_eq!(all["bot_counts"]["20"], 1);
    assert_eq!(all["unassigned_count"], 1);

    let by_bot = c.get("/api/flows?bot_id=10").await.json;
    assert_eq!(by_bot["total"], 2);
    assert_eq!(by_bot["flows"].as_array().unwrap().len(), 2);
    assert_eq!(by_bot["flows"][0]["bot_ids"], json!([10]));
    assert_eq!(by_bot["flows"][0]["step_count"], 1);

    let none_bot = c.get("/api/flows?bot_id=none").await.json;
    assert_eq!(none_bot["total"], 1);
    assert_eq!(none_bot["flows"][0]["name"], "Plain Prompt");

    let by_trigger = c.get("/api/flows?trigger=schedule").await.json;
    assert_eq!(by_trigger["total"], 1);
    assert_eq!(by_trigger["flows"][0]["trigger_kind"], "schedule");

    let by_q = c.get("/api/flows?q=alpha").await.json;
    assert_eq!(by_q["total"], 2);

    let p1 = c.get("/api/flows?page=1&page_size=2").await.json;
    let p2 = c.get("/api/flows?page=2&page_size=2").await.json;
    assert_eq!(p1["total"], 4);
    assert_eq!(p1["page"], 1);
    assert_eq!(p1["page_size"], 2);
    assert_eq!(p1["flows"].as_array().unwrap().len(), 2);
    assert_eq!(p2["flows"].as_array().unwrap().len(), 2);
    assert_ne!(p1["flows"][0]["id"], p2["flows"][0]["id"]);
}
