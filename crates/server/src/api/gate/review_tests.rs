//! Tests of the user's side of the rules about text.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::test_support::Client;

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

fn text_rule(target: &str, status: &str, cases: &[&str]) -> Value {
    json!({
        "category": "text", "action": "contains", "target": target, "result": "allow",
        "phase": "reply", "how": "fix", "replace": "ok", "status": status, "cases": cases,
    })
}

// FR-rule-10
#[tokio::test]
async fn the_rules_page_lists_text_rules_with_their_moment_and_version() {
    let mut c = login("review_list").await;
    let b = c.post("/api/bots", json!({"name": "守門"})).await.json["id"]
        .as_i64()
        .unwrap();
    let list = c.get(&format!("/api/gate/rules?bot={b}")).await;
    let rules = list.json["rules"].as_array().unwrap();
    let trad = rules.iter().find(|r| r["note"] == "@traditional").unwrap();
    assert_eq!(
        (
            trad["phase"].as_str(),
            trad["how"].as_str(),
            trad["status"].as_str()
        ),
        (Some("reply"), Some("fix"), Some("active"))
    );
    assert_eq!(trad["version"], 1);
    assert!(rules.iter().any(|r| r["phase"] == "before"));
}

// FR-rule-8, FR-rule-9
#[tokio::test]
async fn a_candidate_is_accepted_only_if_it_catches_its_cases_and_can_be_turned_down() {
    let mut c = login("review_accept").await;
    let b = c.post("/api/bots", json!({"name": "守門"})).await.json["id"]
        .as_i64()
        .unwrap();
    let bad = c
        .post(
            &format!("/api/gate/rules?bot={b}"),
            text_rule("foo", "candidate", &["bar only"]),
        )
        .await;
    assert_eq!(
        bad.status,
        StatusCode::OK,
        "a candidate is not held to its cases"
    );
    let id = bad.json["id"].as_i64().unwrap();
    let no = c
        .post(&format!("/api/gate/rules/{id}/accept"), json!({}))
        .await;
    assert_eq!(no.status, StatusCode::BAD_REQUEST);
    assert_eq!(no.json["error"], "gate:case_failed");
    let good = c
        .post(
            &format!("/api/gate/rules?bot={b}"),
            text_rule("foo", "candidate", &["say foo"]),
        )
        .await;
    let gid = good.json["id"].as_i64().unwrap();
    let yes = c
        .post(&format!("/api/gate/rules/{gid}/accept"), json!({}))
        .await;
    assert_eq!(yes.json["status"], "active");
    let off = c
        .post(&format!("/api/gate/rules/{id}/dismiss"), json!({}))
        .await;
    assert_eq!(off.json["status"], "dismissed");
    let one = c.get(&format!("/api/gate/rules/{id}/one")).await;
    assert_eq!(one.json["status"], "dismissed");
    assert_eq!(
        c.get("/api/gate/rules/9999/one").await.status,
        StatusCode::NOT_FOUND
    );
}

// FR-rule-10
#[tokio::test]
async fn a_changed_rule_goes_back_to_its_last_version() {
    let mut c = login("review_restore").await;
    let b = c.post("/api/bots", json!({"name": "守門"})).await.json["id"]
        .as_i64()
        .unwrap();
    let r = c
        .post(
            &format!("/api/gate/rules?bot={b}"),
            text_rule("foo", "active", &[]),
        )
        .await;
    let id = r.json["id"].as_i64().unwrap();
    let none = c
        .post(&format!("/api/gate/rules/{id}/restore"), json!({}))
        .await;
    assert_eq!(none.status, StatusCode::BAD_REQUEST);
    let put = c
        .send(
            Method::PUT,
            &format!("/api/gate/rules/{id}"),
            Some(text_rule("bar", "active", &[])),
            &[],
        )
        .await;
    assert_eq!(
        (
            put.json["version"].as_i64(),
            put.json["can_restore"].as_bool()
        ),
        (Some(2), Some(true))
    );
    let back = c
        .post(&format!("/api/gate/rules/{id}/restore"), json!({}))
        .await;
    assert_eq!(
        (back.json["target"].as_str(), back.json["version"].as_i64()),
        (Some("foo"), Some(3))
    );
}

// FR-rule-10
#[tokio::test]
async fn try_it_shows_what_the_rules_make_of_a_text() {
    let mut c = login("review_try").await;
    let b = c.post("/api/bots", json!({"name": "守門"})).await.json["id"]
        .as_i64()
        .unwrap();
    let got = c
        .post(
            "/api/gate/try_text",
            json!({ "bot": b, "phase": "reply", "text": "这是软件" }),
        )
        .await;
    assert_eq!(got.json["text"], "這是軟體");
    assert_eq!(got.json["hits"].as_array().unwrap().len(), 1);
    let simplified = c
        .post(
            "/api/gate/try_text",
            json!({ "bot": b, "phase": "reply", "text": "这是软件", "user": "寫簡體" }),
        )
        .await;
    assert_eq!(simplified.json["text"], "这是软件");
}
