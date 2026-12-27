//! Tests of the browser profiles API.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::AppState;
use crate::test_support::{Client, temp_db, vault_of};

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

#[tokio::test]
async fn the_browser_page_needs_login() {
    let mut c = Client::fresh("browser_login");
    assert_eq!(c.get("/api/browser").await.status, StatusCode::UNAUTHORIZED);
}

// FR-br-2
#[tokio::test]
async fn a_profile_is_added_and_given_to_bots_and_the_list_says_so() {
    let mut c = login("browser_profiles").await;
    let first = c.get("/api/browser").await;
    assert_eq!(first.status, StatusCode::OK);
    assert!(first.json["available"].is_boolean());
    // #532: the browser has windows of its own (a Mac too); headless would come with its reason
    assert_eq!(first.json["headless"], json!(null));
    assert_eq!(first.json["blocked"], json!(null));
    assert_eq!(first.json["profiles"], json!([]));
    let bad = c.post("/api/browser/profiles", json!({"name": "  "})).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let made = c
        .post("/api/browser/profiles", json!({"name": " Work "}))
        .await;
    assert_eq!(made.status, StatusCode::OK);
    assert_eq!(made.json["name"], "Work");
    let id = made.json["id"].as_i64().unwrap_or(0);
    let bot = c.post("/api/bots", json!({"name": "Helper"})).await.json["id"]
        .as_i64()
        .unwrap_or(0);
    let url = format!("/api/browser/profiles/{id}/bots");
    let put = c
        .send(Method::PUT, &url, Some(json!({"bots": [bot]})), &[])
        .await;
    assert_eq!(put.status, StatusCode::OK);
    let list = c.get("/api/browser").await.json;
    assert_eq!(list["profiles"][0]["bots"], json!([bot]));
    let nobody = c
        .send(Method::PUT, &url, Some(json!({"bots": [9999]})), &[])
        .await;
    assert_eq!(nobody.status, StatusCode::NOT_FOUND);
    let missing = c
        .send(
            Method::PUT,
            "/api/browser/profiles/9999/bots",
            Some(json!({"bots": []})),
            &[],
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_live_view_needs_login() {
    let mut c = Client::fresh("browser_live_login");
    assert_eq!(
        c.get("/api/threads/1/browser/live").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// FR-br-14
#[tokio::test]
async fn taking_over_needs_an_open_tab_and_input_needs_taking_over() {
    let mut c = login("browser_take").await;
    let off = c.get("/api/threads/1/live").await;
    assert_eq!(off.json["current"], "none");
    let none = c
        .send(
            Method::PUT,
            "/api/threads/1/browser/taken",
            Some(json!({"taken": true})),
            &[],
        )
        .await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    let back = c
        .send(
            Method::PUT,
            "/api/threads/1/browser/taken",
            Some(json!({"taken": false})),
            &[],
        )
        .await;
    assert_eq!(back.status, StatusCode::OK);
    let state = crate::state::AppState::new(c.db.clone(), crate::test_support::vault_of(&c.db));
    let typed = super::control::apply_input(&state, 1, json!({"type": "text", "text": "x"})).await;
    assert!(typed.is_err());
}

// FR-br-14: once taken over, the person's input still needs a tab, on this computer or on a hand that is there
#[tokio::test]
async fn input_after_taking_over_still_needs_a_tab_to_put_it_in() {
    let c = login("browser_take_input").await;
    let state = crate::state::AppState::new(c.db.clone(), crate::test_support::vault_of(&c.db));
    let input = || json!({"type": "text", "text": "x"});
    let code = |r: Result<(), crate::error::ApiError>| r.unwrap_err().code().to_owned();
    let off = super::control::apply_on(&state, 1, None, input()).await;
    assert_eq!(code(off), "browser_not_taken");
    state.browser().set_taken(1, true);
    assert_eq!(
        code(super::control::apply_on(&state, 1, None, input()).await),
        "browser_not_open"
    );
    assert_eq!(
        code(super::control::apply_on(&state, 1, Some(1), input()).await),
        "browser_not_open"
    );
    assert_eq!(
        code(super::control::apply_on(&state, 1, Some(77), input()).await),
        "browser_not_open"
    );
}

// FR-br-22
#[tokio::test]
async fn the_post_log_can_be_searched_by_bot_site_and_date() {
    let mut c = login("browser_posts").await;
    let bot = |n: &str| json!({"name": n});
    let a = c.post("/api/bots", bot("A")).await.json["id"]
        .as_i64()
        .unwrap_or(0);
    let b = c.post("/api/bots", bot("B")).await.json["id"]
        .as_i64()
        .unwrap_or(0);
    let profile = c
        .post("/api/browser/profiles", json!({"name": "p"}))
        .await
        .json["id"]
        .as_i64()
        .unwrap_or(0);
    for (bot_id, site, url) in [
        (a, "forum.test", "forum.test/t/1"),
        (b, "forum.test", "forum.test/t/2"),
        (a, "news.test", "news.test/n/1"),
    ] {
        let row = anybot_store::NewBrowserPost {
            profile_id: profile,
            bot_id,
            thread_id: 0,
            site: site.to_owned(),
            post_url: url.to_owned(),
            sent_url: format!("https://{url}#c1"),
            text: "hello".to_owned(),
        };
        c.db.record_browser_post(row, 60).await.expect("record");
    }
    let all = c.get("/api/browser/posts").await.json;
    assert_eq!(all["posts"].as_array().map(Vec::len), Some(3));
    let mine = c.get(&format!("/api/browser/posts?bot={a}")).await.json;
    assert_eq!(mine["posts"].as_array().map(Vec::len), Some(2));
    let site = c.get("/api/browser/posts?site=Forum.test").await.json;
    assert_eq!(site["posts"].as_array().map(Vec::len), Some(2));
    let later = c.get("/api/browser/posts?from=99999999999999").await.json;
    assert_eq!(later["posts"], json!([]));
    let sent = &all["posts"][0]["sent_url"];
    assert!(sent.as_str().is_some_and(|s| s.ends_with("#c1")));
}

// #532: deleting a Bot deletes its own browser profile (the row and the folder with its logins); a shared one stays
#[tokio::test]
async fn deleting_a_bot_deletes_its_own_browser_profile_and_folder() {
    let mut c = login("browser_bot_delete").await;
    let ann = c.post("/api/bots", json!({"name": "Ann"})).await.json["id"]
        .as_i64()
        .unwrap();
    let bob = c.post("/api/bots", json!({"name": "Bob"})).await.json["id"]
        .as_i64()
        .unwrap();
    let own = c.db.default_browser_profile(ann, "Ann").await.unwrap();
    let shared = c.db.create_browser_profile("Shop").await.unwrap();
    let path = format!("/api/browser/profiles/{}/bots", shared.id);
    let r = c
        .send(Method::PUT, &path, Some(json!({"bots": [ann, bob]})), &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let root = anybot_tools::paths::data_dir(&c.db).join("browser/profiles");
    for id in [own.id, shared.id] {
        let dir = root.join(id.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Cookies"), "x").unwrap();
    }
    let r = c
        .send(Method::DELETE, &format!("/api/bots/{ann}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!root.join(own.id.to_string()).exists());
    assert!(root.join(shared.id.to_string()).join("Cookies").exists());
    let left = c.get("/api/browser").await.json["profiles"].clone();
    assert_eq!(left.as_array().map(Vec::len), Some(1));
    assert_eq!(left[0]["id"], shared.id);
    assert_eq!(left[0]["bots"], json!([bob]));
}

#[tokio::test]
async fn the_browser_page_reports_when_sandbox_blocks_startup() {
    let db = temp_db("browser_blocked");
    let state = AppState::new(db.clone(), vault_of(&db));
    state
        .browser()
        .set_blocked(Some(anybot_browser::StartBlocked::Userns));
    let mut c = Client::with_state(db, state);
    assert_eq!(
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await
            .status,
        StatusCode::OK
    );
    let r = c.get("/api/browser").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["blocked"], json!("userns_blocked"));
}

#[tokio::test]
async fn the_browser_page_says_whether_the_persons_chrome_can_be_driven() {
    let db = temp_db("browser_person");
    let state = AppState::new(db.clone(), vault_of(&db));
    let browser = state.browser().clone();
    let mut c = Client::with_state(db, state);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let dir = anybot_store::scratch::path("server-tests", "person-chrome");
    std::fs::create_dir_all(&dir).unwrap();
    let browser = browser
        .on_a_desktop(false)
        .with_person_dirs(vec![dir.clone()]);
    // no desktop: there is no Chrome of theirs to drive
    let r = c.get("/api/browser").await.json;
    assert_eq!(r["person_chrome"], json!(null));
    let _browser = browser.on_a_desktop(true);
    let r = c.get("/api/browser").await.json;
    assert_eq!(r["person_chrome"], json!(false));
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let n = port.local_addr().unwrap().port();
    std::fs::write(
        dir.join("DevToolsActivePort"),
        format!("{n}\n/devtools/browser/x"),
    )
    .unwrap();
    let r = c.get("/api/browser").await.json;
    assert_eq!(r["person_chrome"], json!(true));
}

// INV-show-1: the person shows the Bot a job in its tab: each thing they do is a step, in their order
#[tokio::test]
async fn what_the_person_does_in_the_tab_while_showing_is_written_down() {
    let db = temp_db("browser_show");
    let state = AppState::new(db.clone(), vault_of(&db));
    if state.browser().executable().is_none() {
        eprintln!("skipping: no Chromium found");
        return;
    }
    let mut c = Client::with_state(db, state.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let bot = c.post("/api/bots", json!({"name": "Learner"})).await.json["id"].clone();
    let t = c.post(&format!("/api/bots/{bot}/threads"), json!({})).await;
    let thread = t.json["id"].as_i64().unwrap();
    let url = format!("/api/threads/{thread}/show");
    let on = c.send(Method::PUT, &url, Some(json!({})), &[]).await;
    assert_eq!(
        (on.status, &on.json["on"]),
        (StatusCode::OK, &json!(true)),
        "{}",
        on.text
    );
    let page = state.browser().live_page(thread).await.unwrap();
    page.evaluate("document.body.innerHTML = '<input id=i aria-label=City style=\"position:fixed;left:0;top:0;width:300px;height:100px\">'")
        .await
        .unwrap();
    let press = |kind: &str| json!({"type": kind, "x": 50, "y": 50, "button": "left", "count": 1});
    for input in [
        press("move"),
        press("down"),
        press("up"),
        json!({"type": "text", "text": "Taipei"}),
        json!({"type": "key", "key": "Enter"}),
        json!({"type": "nav", "op": "reload"}),
    ] {
        let done = super::control::apply_input(&state, thread, input.clone()).await;
        assert!(done.is_ok(), "{input}");
    }
    let steps = c.get(&url).await.json["steps"].to_string();
    assert!(
        steps.contains("City") && steps.contains("Taipei"),
        "{steps}"
    );
    let off = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(off.json["on"], false);
    state.browser().shutdown_all().await;
}
