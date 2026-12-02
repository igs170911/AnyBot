//! The secrets API: values go in and never come out; the recovery key flow.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::AppState;
use crate::test_support::{Client, Reply, temp_db, vault_of};

const VALUE: &str = "ghp_canary_value_12345";

async fn login(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

async fn send(c: &mut Client, m: Method, path: &str, body: serde_json::Value) -> Reply {
    c.send(m, path, Some(body), &[]).await
}

fn new_key() -> serde_json::Value {
    json!({"kind": "command_key", "name": "github", "env_name": "GITHUB_TOKEN", "hint": "gh 用", "bots": [], "value": VALUE})
}

#[tokio::test]
async fn value_is_never_returned() {
    let (mut c, _s) = login("secrets-api").await;
    let r = c.post("/api/secrets", new_key()).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let id = r.json["secret"]["id"].as_i64().unwrap();
    assert!(!r.text.contains("canary"));
    let list = c.get("/api/secrets").await;
    assert_eq!(list.json["secrets"][0]["name"], "github");
    assert_eq!(list.json["locked"], serde_json::Value::Null);
    assert!(!list.text.contains("canary"));
    let patch = json!({"hint": "新的提示", "value": "another-value-999"});
    let r = send(&mut c, Method::PUT, &format!("/api/secrets/{id}"), patch).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!r.text.contains("another"));
    // Bad input is a 400 with an explanation; same name is refused.
    assert_eq!(
        c.post("/api/secrets", new_key()).await.status,
        StatusCode::BAD_REQUEST
    );
    let bad = json!({"kind": "nope", "name": "x", "value": "v"});
    assert_eq!(
        c.post("/api/secrets", bad).await.status,
        StatusCode::BAD_REQUEST
    );
    let url = format!("/api/secrets/{id}");
    let gone = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    let again = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn needs_login() {
    let db = temp_db("secrets-auth");
    let mut c = Client::new(db);
    assert_eq!(c.get("/api/secrets").await.status, StatusCode::UNAUTHORIZED);
}

// FR-set-21
#[tokio::test]
async fn recovery_first_time_then_password() {
    let (mut c, _s) = login("secrets-recovery").await;
    let first = c.post("/api/secrets/recovery/show", json!({})).await;
    assert_eq!(first.status, StatusCode::OK);
    let words = first.json["words"].as_array().unwrap().clone();
    assert_eq!(words.len(), 24);
    assert_eq!(
        c.get("/api/secrets").await.json["recovery_acknowledged"],
        false
    );
    let ack = c.post("/api/secrets/recovery/acknowledge", json!({})).await;
    assert_eq!(ack.status, StatusCode::NO_CONTENT);
    // After that the words need the password again.
    let wrong = c
        .post(
            "/api/secrets/recovery/show",
            json!({"password": "nope-nope"}),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    let ok = c
        .post(
            "/api/secrets/recovery/show",
            json!({"password": "longenough"}),
        )
        .await;
    assert_eq!(ok.json["words"].as_array().unwrap(), &words);
}

#[tokio::test]
async fn restore_on_a_machine_that_lost_its_key() {
    let (mut c, s) = login("secrets-restore").await;
    c.post("/api/secrets", new_key()).await;
    let words = c.post("/api/secrets/recovery/show", json!({})).await.json["words"].clone();
    // A server on the same database but with no master key.
    let dir = s.db().path().parent().unwrap().to_path_buf();
    std::fs::remove_file(dir.join("master.key")).unwrap();
    let mut c2 = c.restarted();
    // `restarted` builds a new state over the same files, so the key is gone.
    let list = c2.get("/api/secrets").await;
    assert!(list.json["locked"].is_string(), "{}", list.text);
    let bad = c2
        .post(
            "/api/secrets/recovery/restore",
            json!({"words": "abandon abandon"}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let joined = words
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(" ");
    let ok = c2
        .post("/api/secrets/recovery/restore", json!({"words": joined}))
        .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    assert_eq!(
        c2.get("/api/secrets").await.json["locked"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn refusals_are_codes_with_params_not_chinese_text() {
    let (mut c, _s) = login("secrets-codes").await;
    let mut long = new_key();
    long["name"] = json!(" padded ");
    let r = c.post("/api/secrets", long).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "secret_name_empty");
    let mut env = new_key();
    env["env_name"] = json!("1BAD");
    assert_eq!(
        c.post("/api/secrets", env).await.json["code"],
        "secret_env_bad"
    );
    assert_eq!(
        c.post("/api/secrets", new_key()).await.status,
        StatusCode::CREATED
    );
    let again = c.post("/api/secrets", new_key()).await;
    assert_eq!(again.json["code"], "secret_name_taken");
}

fn login_fields() -> serde_json::Value {
    json!({"sites": ["https://threads.net"], "username": "me", "password": "Hunter2-pass", "totp": "GEZDGNBVGY3TQOJQ"})
}

#[tokio::test]
async fn login_card_contact_are_added_and_never_listed_with_values() {
    let (mut c, _s) = login("secrets-kinds").await;
    let add = |kind: &str, name: &str, fields: serde_json::Value| json!({"kind": kind, "name": name, "hint": "h", "fields": fields});
    let r = c
        .post("/api/secrets", add("login", "threads", login_fields()))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    assert_eq!(r.json["secret"]["meta"]["username"], "me");
    assert_eq!(r.json["secret"]["meta"]["has_totp"], true);
    let card = json!({"number": "4242 4242 4242 4242", "expiry": "12/29", "cvv": "987"});
    let r = c.post("/api/secrets", add("card", "visa", card)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    let card_id = r.json["secret"]["id"].as_i64().unwrap();
    assert_eq!(r.json["secret"]["meta"]["last4"], "4242");
    let r = c
        .post(
            "/api/secrets",
            add("contact", "home", json!({"name": "Dan", "email": "d@x.io"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text);
    // Bad input: Luhn, too many sites, no fields at all.
    let luhn = json!({"number": "4242424242424241", "expiry": "12/29"});
    let r = c.post("/api/secrets", add("card", "bad", luhn)).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("secret_card_luhn"))
    );
    let sites: Vec<String> = (0..11).map(|i| format!("https://s{i}.com")).collect();
    let many = json!({"sites": sites, "password": "x"});
    assert_eq!(
        c.post("/api/secrets", add("login", "many", many))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let none = json!({"kind": "login", "name": "none"});
    assert_eq!(
        c.post("/api/secrets", none).await.status,
        StatusCode::BAD_REQUEST
    );
    // The list has no values; the card number cannot be changed, the holder can.
    let list = c.get("/api/secrets").await;
    // the security code as a JSON string: a creation time may well contain 987
    for secret in [
        "Hunter2",
        "GEZDGNBV",
        "4242424242424242",
        "\"987\"",
        "d@x.io",
    ] {
        assert!(!list.text.contains(secret), "{secret}: {}", list.text);
    }
    let url = format!("/api/secrets/{card_id}");
    let renumber = json!({"fields": {"number": "5555555555554444"}});
    let r = send(&mut c, Method::PUT, &url, renumber).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("secret_card_locked"))
    );
    let r = send(
        &mut c,
        Method::PUT,
        &url,
        json!({"fields": {"holder": "A B"}}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert!(!r.text.contains("4242424242424242"));
}

// FR-sec-19
#[tokio::test]
async fn revealing_needs_the_login_password_again() {
    let (mut c, _s) = login("secrets-reveal").await;
    let body = json!({"kind": "login", "name": "threads", "fields": login_fields()});
    let id = c.post("/api/secrets", body).await.json["secret"]["id"]
        .as_i64()
        .unwrap();
    let url = format!("/api/secrets/{id}/reveal");
    let r = c.post(&url, json!({})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "no password");
    assert!(!r.text.contains("Hunter2"));
    let r = c.post(&url, json!({"password": "wrong-password"})).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("wrong_password"))
    );
    assert!(!r.text.contains("Hunter2"));
    let r = c.post(&url, json!({"password": "longenough"})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["value"]["password"], "Hunter2-pass");
    assert_eq!(r.json["totp_code"].as_str().map(str::len), Some(6));
    let gone = c
        .post("/api/secrets/999/reveal", json!({"password": "longenough"}))
        .await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    // A service key reveals as a plain string.
    let k = c.post("/api/secrets", new_key()).await.json["secret"]["id"]
        .as_i64()
        .unwrap();
    let r = c
        .post(
            &format!("/api/secrets/{k}/reveal"),
            json!({"password": "longenough"}),
        )
        .await;
    assert_eq!(r.json["value"], VALUE);
}

// FR-sec-21
#[tokio::test]
async fn csv_import_lists_then_adds_logins() {
    let (mut c, _s) = login("secrets-import").await;
    let chrome = "name,url,username,password,note\n\
        threads,https://threads.net/login,me,Pw-1-secret,\n\
        no password,https://x.com,me,,\n\
        \"quoted, name\",https://y.com,you,\"pw,2\",n\n";
    let preview = c.post("/api/secrets/import", json!({"csv": chrome})).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.text);
    let st: Vec<_> = preview.json["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["status"].as_str().unwrap())
        .collect();
    assert_eq!(st, ["ok", "error", "ok"]);
    assert_eq!(preview.json["rows"][1]["code"], "secret_login_password");
    assert_eq!(preview.json["imported"], 0);
    assert_eq!(
        c.get("/api/secrets").await.json["secrets"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let done = c
        .post(
            "/api/secrets/import",
            json!({"csv": chrome, "commit": true}),
        )
        .await;
    assert_eq!(done.json["imported"], 2);
    let list = c.get("/api/secrets").await;
    assert_eq!(list.json["secrets"].as_array().unwrap().len(), 2);
    assert!(!list.text.contains("Pw-1-secret"));
    // Again: the same lines already exist.
    let again = c.post("/api/secrets/import", json!({"csv": chrome})).await;
    assert_eq!(again.json["rows"][0]["status"], "exists");
    // Bitwarden: only logins, address column is login_uri, header order differs.
    let bw = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
        ,,login,bank,,,0,https://bank.com,me,pw-bank,gezdgnbv\n,,note,memo,text,,0,,,,\n";
    let r = c
        .post("/api/secrets/import", json!({"csv": bw, "commit": true}))
        .await;
    assert_eq!(
        (
            r.json["imported"].as_i64(),
            r.json["rows"].as_array().map(Vec::len)
        ),
        (Some(1), Some(1))
    );
    let empty = c.post("/api/secrets/import", json!({"csv": "a,b\n"})).await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
}
