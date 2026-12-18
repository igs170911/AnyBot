//! Tests of the permission gate API.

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

async fn bot(c: &mut Client) -> i64 {
    let r = c.post("/api/bots", json!({"name": "守門"})).await;
    r.json["id"].as_i64().unwrap()
}

fn rule(target: &str, result: &str) -> Value {
    json!({ "category": "file", "action": "read", "target": target, "result": result })
}

#[tokio::test]
async fn the_gate_api_needs_login() {
    let mut c = Client::fresh("gate_login");
    assert_eq!(
        c.get("/api/gate/rules?bot=0").await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_bot_has_the_default_rules_and_they_can_be_edited() {
    let mut c = login("gate_rules").await;
    let b = bot(&mut c).await;
    let list = c.get(&format!("/api/gate/rules?bot={b}")).await;
    let rules = list.json["rules"].as_array().unwrap().clone();
    assert!(
        rules
            .iter()
            .any(|r| r["target"] == "~/.ssh/**" && r["result"] == "block")
    );
    let template = c.get("/api/gate/rules?bot=0").await;
    assert_eq!(
        template.json["rules"].as_array().unwrap().len(),
        rules.len()
    );
    // add, edit, switch off, delete
    let made = c
        .post(&format!("/api/gate/rules?bot={b}"), rule("/x/**", "allow"))
        .await;
    assert_eq!(made.status, StatusCode::OK);
    let id = made.json["id"].as_i64().unwrap();
    let mut edit = rule("/y/**", "ask");
    edit["enabled"] = json!(false);
    edit["note"] = json!("my note");
    let r = c
        .send(
            Method::PUT,
            &format!("/api/gate/rules/{id}"),
            Some(edit),
            &[],
        )
        .await;
    assert_eq!(
        (r.json["target"].as_str(), r.json["enabled"].as_bool()),
        (Some("/y/**"), Some(false))
    );
    let r = c
        .send(Method::DELETE, &format!("/api/gate/rules/{id}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = c
        .send(Method::DELETE, &format!("/api/gate/rules/{id}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn bad_rules_and_unknown_bots_are_refused_with_codes() {
    let mut c = login("gate_bad").await;
    let b = bot(&mut c).await;
    let mut bad = rule("x", "allow");
    bad["category"] = json!("nope");
    let r = c.post(&format!("/api/gate/rules?bot={b}"), bad).await;
    assert_eq!(
        (r.status, r.json["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("gate:bad_category"))
    );
    let r = c
        .post(&format!("/api/gate/rules?bot={b}"), rule("  ", "allow"))
        .await;
    assert_eq!(r.json["error"], "gate:bad_target");
    assert_eq!(
        c.get("/api/gate/rules?bot=999").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn try_it_says_what_decides() {
    let mut c = login("gate_try").await;
    let b = bot(&mut c).await;
    let body = json!({ "bot": b, "category": "command", "text": "cat ~/.ssh/id_rsa" });
    let r = c.post("/api/gate/try", body).await;
    assert_eq!(r.json["outcome"], "block");
    assert_eq!(r.json["rule"]["target"], "~/.ssh/**");
    let body = json!({ "bot": b, "category": "command", "text": "ls" });
    assert_eq!(c.post("/api/gate/try", body).await.json["outcome"], "allow");
    let body = json!({ "bot": b, "category": "command", "text": "bash run.sh" });
    let r = c.post("/api/gate/try", body).await;
    assert_eq!(
        (r.json["outcome"].as_str(), r.json["why"].as_str()),
        (Some("ask"), Some("unreadable"))
    );
    let body = json!({ "bot": b, "category": "command", "text": " " });
    assert_eq!(
        c.post("/api/gate/try", body).await.status,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn answering_a_card_that_is_not_waiting_is_a_conflict() {
    let mut c = login("gate_answer").await;
    let body = json!({ "thread_id": 1, "turn_id": 1, "call_id": "x", "choice": "allow_once" });
    assert_eq!(
        c.post("/api/gate/answer", body).await.status,
        StatusCode::CONFLICT
    );
    let body = json!({ "thread_id": 1, "turn_id": 1, "call_id": "x", "choice": "yes" });
    assert_eq!(
        c.post("/api/gate/answer", body).await.json["error"],
        "gate:bad_choice"
    );
    let body = json!({ "thread_id": 1, "turn_id": 1, "call_id": "x", "choice": "allow_always",
        "rules": [{ "category": "file", "action": "read", "target": " " }] });
    assert_eq!(
        c.post("/api/gate/answer", body).await.json["error"],
        "gate:bad_target"
    );
}

#[tokio::test]
async fn the_sandbox_list_comes_from_the_same_rules() {
    let mut c = login("gate_sandbox").await;
    let b = bot(&mut c).await;
    let r = c.get(&format!("/api/gate/sandbox?bot={b}")).await;
    let read: Vec<&str> = r.json["deny_read"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(read.iter().any(|p| p.ends_with("/.ssh/**")));
    // a new block rule shows up at once; switching to allow-all empties the list
    c.post(
        &format!("/api/gate/rules?bot={b}"),
        json!({ "category": "file", "action": "*", "target": "/secret/**", "result": "block" }),
    )
    .await;
    let r = c.get(&format!("/api/gate/sandbox?bot={b}")).await;
    assert!(
        r.json["deny_write"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "/secret/**")
    );
    let r = c
        .send(
            Method::PUT,
            &format!("/api/settings/bot.permission_mode?bot={b}"),
            Some(json!({"value": "allow_all"})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = c.get(&format!("/api/gate/sandbox?bot={b}")).await;
    // 「allow all」 closes only AnyBot's own folder
    let own = format!("{}/**", anybot_tools::paths::data_dir(&c.db).display());
    assert_eq!(r.json["deny_read"], json!([own]));
}

#[tokio::test]
async fn a_private_file_cannot_be_attached() {
    let mut c = login("gate_attach").await;
    let b = bot(&mut c).await;
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let up = c
        .send_bytes(Method::POST, "/api/attachments?name=id_rsa", b"k".to_vec())
        .await;
    let id = up.json["id"].as_str().unwrap().to_owned();
    let r = c
        .post(
            &format!("/api/threads/{t}/messages"),
            json!({ "client_id": "a", "text": "x", "attachments": [id] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(
        r.json["error"]
            .as_str()
            .unwrap()
            .starts_with("gate:attachment_blocked:")
    );
    let ok = c
        .send_bytes(
            Method::POST,
            "/api/attachments?name=notes.txt",
            b"n".to_vec(),
        )
        .await;
    let id = ok.json["id"].as_str().unwrap().to_owned();
    let r = c
        .post(
            &format!("/api/threads/{t}/messages"),
            json!({ "client_id": "b", "text": "x", "attachments": [id] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn open_lists_the_bots_in_allow_all_mode() {
    let mut c = login("gate_open").await;
    let b = bot(&mut c).await;
    assert_eq!(c.get("/api/gate/open").await.json["bots"], json!([]));
    let url = format!("/api/settings/bot.permission_mode?bot={b}");
    let put = |v: &str| Some(json!({"value": v}));
    let r = c.send(Method::PUT, &url, put("allow_all"), &[]).await;
    assert_eq!(r.status, StatusCode::OK);
    let open = c.get("/api/gate/open").await;
    assert_eq!(open.json["bots"], json!([{"id": b, "name": "守門"}]));
    c.send(Method::PUT, &url, put("rules"), &[]).await;
    assert_eq!(c.get("/api/gate/open").await.json["bots"], json!([]));
}

// FR-chat-9
#[tokio::test]
async fn an_attachment_is_checked_when_it_is_uploaded_and_the_refusal_is_logged() {
    let mut c = login("gate_upload").await;
    let b = bot(&mut c).await;
    let bad = c
        .send_bytes(
            Method::POST,
            &format!("/api/attachments?name=KEY.pem&bot={b}"),
            b"k".to_vec(),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert!(
        bad.json["error"]
            .as_str()
            .unwrap()
            .starts_with("gate:attachment_blocked:")
    );
    let ok = c
        .send_bytes(
            Method::POST,
            &format!("/api/attachments?name=notes.txt&bot={b}"),
            b"n".to_vec(),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    let events = c.db.read_since(0, 1000).await.unwrap();
    let logged: Vec<_> = events
        .iter()
        .filter(|e| e.data.kind == "gate.attachment_blocked")
        .collect();
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].data.bot_id, Some(b));
    assert!(logged[0].data.body.contains("KEY.pem"));
}

#[tokio::test]
async fn capabilities_get_and_put_sync_tool_switch_and_rules_together() {
    let mut c = login("gate_caps").await;
    let b = bot(&mut c).await;

    let initial = c.get(&format!("/api/gate/capabilities?bot={b}")).await;
    assert_eq!(initial.status, StatusCode::OK);
    let caps = initial.json["capabilities"].as_array().unwrap();
    assert_eq!(caps.len(), 4);

    let updated = c
        .send(
            Method::PUT,
            "/api/gate/capabilities",
            Some(json!({ "bot": b, "capability": "files", "level": "develop" })),
            &[],
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK);
    let files = updated.json["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "files")
        .unwrap();
    assert_eq!(files["level"], "develop");
    assert_eq!(files["tool_enabled"], true);
    assert_eq!(files["aligned"], true);

    // Setting and rules are both updated in sync.
    let setting = c
        .get(&format!("/api/settings/bot.tools.files?bot={b}"))
        .await;
    assert_eq!(setting.json["value"], json!(true));
    let rules = c.get(&format!("/api/gate/rules?bot={b}")).await;
    assert!(
        rules.json["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["category"] == "command"
                && r["target"] == "cargo"
                && r["result"] == "allow")
    );

    // Invalid capability/level combination returns 400.
    let bad = c
        .send(
            Method::PUT,
            "/api/gate/capabilities",
            Some(json!({ "bot": b, "capability": "files", "level": "interact" })),
            &[],
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}
