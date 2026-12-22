//! Tests of the thread list API.

use std::time::Duration;

use anybot_store::NewEvent;
use axum::Router;
use axum::http::{Method, StatusCode, header};
use axum::routing::post;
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
    let r = c.post("/api/bots", json!({"name": "小聊"})).await;
    r.json["id"].as_i64().unwrap()
}

async fn put(c: &mut Client, path: &str, body: Value) -> crate::test_support::Reply {
    c.send(Method::PUT, path, Some(body), &[]).await
}

async fn said(c: &Client, thread: i64, kind: &str, text: &str) -> u64 {
    let mut e = NewEvent::new(kind, "user", json!({ "text": text }).to_string());
    e.thread_id = Some(thread);
    c.db.append(e).await.unwrap()
}

fn ids(list: &Value) -> Vec<i64> {
    list["threads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn thread_api_crud() {
    let mut c = login("thr_crud").await;
    let b = bot(&mut c).await;
    let list = format!("/api/bots/{b}/threads");
    assert_eq!(c.get(&list).await.json["threads"], json!([]));
    let t1 = c.post(&list, json!({})).await.json;
    let t2 = c.post(&list, json!({})).await.json;
    let (id1, id2) = (t1["id"].as_i64().unwrap(), t2["id"].as_i64().unwrap());
    assert_eq!(t1["state"], "idle");
    assert_eq!(ids(&c.get(&list).await.json), [id2, id1], "newest first");
    // the Bot's thread is the most recent one
    assert_eq!(
        c.get(&format!("/api/bots/{b}/thread")).await.json["id"],
        id2
    );
    assert_eq!(
        c.post("/api/bots/99/threads", json!({})).await.status,
        StatusCode::NOT_FOUND
    );

    // rename, clear, refuse
    let p = format!("/api/threads/{id1}");
    let r = put(&mut c, &p, json!({"title": "晚餐計畫"})).await;
    assert_eq!(
        (r.status, r.json["title"].clone()),
        (StatusCode::OK, json!("晚餐計畫"))
    );
    assert_eq!(r.json["title_custom"], "晚餐計畫");
    let r = put(&mut c, &p, json!({"title": "長".repeat(41)})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        put(&mut c, &p, json!({"title": ""})).await.json["title"],
        ""
    );

    // archive hides it from the list, restore brings it back
    assert_eq!(
        put(&mut c, &p, json!({"archived": true})).await.json["archived"],
        true
    );
    assert_eq!(ids(&c.get(&list).await.json), [id2]);
    let old = c.get(&format!("{list}?archived=true")).await.json;
    assert_eq!(ids(&old), [id1]);
    put(&mut c, &p, json!({"archived": false})).await;
    assert_eq!(ids(&c.get(&list).await.json).len(), 2);

    // delete
    let r = c.send(Method::DELETE, &p, None, &[]).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!ids(&c.get(&list).await.json).contains(&id1));
    assert_eq!(
        c.get(&format!("{p}/messages")).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        c.send(Method::DELETE, &p, None, &[]).await.status,
        StatusCode::NOT_FOUND
    );

    // undo: back in the list and open again; nothing to undo twice
    let back = format!("{p}/restore");
    let r = c.post(&back, json!({})).await;
    assert_eq!((r.status, &r.json["id"]), (StatusCode::OK, &json!(id1)));
    assert!(ids(&c.get(&list).await.json).contains(&id1));
    assert_eq!(c.get(&format!("{p}/messages")).await.status, StatusCode::OK);
    assert_eq!(c.post(&back, json!({})).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn fork_from_a_message() {
    let mut c = login("thr_fork").await;
    let b = bot(&mut c).await;
    let list = format!("/api/bots/{b}/threads");
    let id1 = c.post(&list, json!({})).await.json["id"].as_i64().unwrap();
    let p = format!("/api/threads/{id1}");
    let q = said(&c, id1, "chat.user", "問").await;
    let r = c.post(&format!("{p}/fork"), json!({"seq": q})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["forked_from"], json!({"thread_id": id1, "seq": q}));
    let bad = c.post(&format!("{p}/fork"), json!({"seq": 99999})).await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND);
    let page = c.get(&format!("{p}/messages")).await.json;
    assert!(page["inherited"].as_array().unwrap().is_empty());
    let fork_id = r.json["id"].as_i64().unwrap();
    let page = c
        .get(&format!("/api/threads/{fork_id}/messages"))
        .await
        .json;
    assert_eq!(page["inherited"][0]["text"], "問");
    assert_eq!(page["forked_from"]["thread_id"], id1);
}

#[tokio::test]
async fn unread_follows_the_device_read_mark() {
    let mut c = login("thr_unread").await;
    let b = bot(&mut c).await;
    let list = format!("/api/bots/{b}/threads");
    let id1 = c.post(&list, json!({})).await.json["id"].as_i64().unwrap();
    let p = format!("/api/threads/{id1}");
    let reply = said(&c, id1, "text.done", "答").await;
    let unread = |l: &Value, id: i64| {
        l["threads"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap()["unread"]
            .clone()
    };
    assert_eq!(unread(&c.get(&list).await.json, id1), true);
    let mut other = c.another();
    let r = other
        .post("/api/auth/login", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c.post(&format!("{p}/read"), json!({"seq": reply})).await;
    assert_eq!(unread(&c.get(&list).await.json, id1), false);
    // the other device logged in after that reply, so it is read there too
    assert_eq!(unread(&other.get(&list).await.json, id1), false);
    said(&c, id1, "text.done", "又答").await;
    assert_eq!(unread(&c.get(&list).await.json, id1), true);
    assert_eq!(unread(&other.get(&list).await.json, id1), true);
}

#[tokio::test]
async fn new_device_starts_with_nothing_unread() {
    let mut c = login("thr_new_device").await;
    let b = bot(&mut c).await;
    let list = format!("/api/bots/{b}/threads");
    let id1 = c.post(&list, json!({})).await.json["id"].as_i64().unwrap();
    said(&c, id1, "text.done", "舊的答").await;
    let mut other = c.another();
    other
        .post("/api/auth/login", json!({"password": "longenough"}))
        .await;
    assert_eq!(other.get(&list).await.json["threads"][0]["unread"], false);
    // the first device has not read it yet
    assert_eq!(c.get(&list).await.json["threads"][0]["unread"], true);
}

// FR-thr-7, NFR-thr-4
#[tokio::test]
async fn thread_list_is_paged() {
    let mut c = login("thr_paged").await;
    let b = bot(&mut c).await;
    let list = format!("/api/bots/{b}/threads");
    for _ in 0..5 {
        c.post(&list, json!({})).await;
    }
    let first = c.get(&format!("{list}?limit=2")).await.json;
    let second = c
        .get(&format!(
            "{list}?limit=2&before={}",
            first["next_before"].as_str().unwrap()
        ))
        .await
        .json;
    let rest = c
        .get(&format!(
            "{list}?limit=2&before={}",
            second["next_before"].as_str().unwrap()
        ))
        .await
        .json;
    assert_eq!(ids(&first).len() + ids(&second).len() + ids(&rest).len(), 5);
    assert_eq!(rest["next_before"], Value::Null);
    let mut all = [ids(&first), ids(&second), ids(&rest)].concat();
    all.dedup();
    assert_eq!(all.len(), 5);
    assert_eq!(
        c.get(&format!("{list}?before=x")).await.status,
        StatusCode::BAD_REQUEST
    );
}

/// A service that accepts the request and never answers.
async fn silent_service() -> String {
    let app = Router::new().route(
        "/v1/chat/completions",
        post(|| async {
            std::future::pending::<()>().await;
            ([(header::CONTENT_TYPE, "text/event-stream")], "")
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    base
}

// FR-thr-13
#[tokio::test]
async fn running_thread_cannot_be_archived() {
    let mut c = login("thr_busy").await;
    let b = bot(&mut c).await;
    let url = silent_service().await;
    let p = c
        .post("/api/providers", json!({"name": "慢", "base_url": url}))
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    c.db.record_provider_test(p, Some(vec!["m1".into()]), None)
        .await
        .unwrap();
    let model = json!({"provider_id": p, "model": "m1", "thinking": "auto"});
    let r = put(
        &mut c,
        &format!("/api/bots/{b}/models"),
        json!({"main": model, "fallbacks": []}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let r = c
        .post(
            &format!("/api/threads/{t}/messages"),
            json!({"client_id": "a", "text": "嗨"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let path = format!("/api/threads/{t}");
    let mut state = Value::Null;
    for _ in 0..500 {
        state = c.get(&format!("/api/bots/{b}/threads")).await.json["threads"][0]["state"].clone();
        if state == "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(state, "running");
    let r = put(&mut c, &path, json!({"archived": true})).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    c.post(&format!("{path}/stop"), json!({})).await;
    for _ in 0..500 {
        if c.get(&format!("{path}/messages")).await.json["running"] == false {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let r = put(&mut c, &path, json!({"archived": true})).await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn one_thread_can_be_read_by_id() {
    let mut c = login("thr_show").await;
    let b = bot(&mut c).await;
    let id = c
        .post(&format!("/api/bots/{b}/threads"), json!({}))
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    let p = format!("/api/threads/{id}");
    c.send(Method::PUT, &p, Some(json!({"title": "專案"})), &[])
        .await;
    assert_eq!(c.get(&p).await.json["title"], "專案");
    assert_eq!(
        c.get("/api/threads/9999").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn reactions_are_events_shown_in_the_page_and_never_sent_to_the_model() {
    let mut c = login("thr_react").await;
    let b = bot(&mut c).await;
    let id = c
        .post(&format!("/api/bots/{b}/threads"), json!({}))
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    let mut started = NewEvent::new("turn.started", "bot", "{}");
    started.thread_id = Some(id);
    started.turn_id = Some(1);
    let turn = c.db.append(started).await.unwrap();
    let p = format!("/api/threads/{id}");
    let r = c
        .post(
            &format!("{p}/reactions"),
            json!({"seq": turn, "emoji": "👍", "on": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let page = c.get(&format!("{p}/messages")).await.json;
    assert_eq!(page["items"][0]["reactions"], json!(["👍"]));
    c.post(
        &format!("{p}/reactions"),
        json!({"seq": turn, "emoji": "👍", "on": false}),
    )
    .await;
    let page = c.get(&format!("{p}/messages")).await.json;
    assert_eq!(page["items"][0]["reactions"], json!([]));
    let bad = c
        .post(
            &format!("{p}/reactions"),
            json!({"seq": turn + 99, "emoji": "👍", "on": true}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND);
    let empty = c
        .post(
            &format!("{p}/reactions"),
            json!({"seq": turn, "emoji": " ", "on": true}),
        )
        .await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn page_tells_how_far_this_device_has_read() {
    let mut c = login("thr_read_seq").await;
    let b = bot(&mut c).await;
    let id = c
        .post(&format!("/api/bots/{b}/threads"), json!({}))
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    let p = format!("/api/threads/{id}");
    let reply = said(&c, id, "text.done", "答").await;
    let before = c.get(&format!("{p}/messages")).await.json["read_seq"]
        .as_u64()
        .unwrap();
    assert!(before < reply);
    c.post(&format!("{p}/read"), json!({"seq": reply})).await;
    assert_eq!(
        c.get(&format!("{p}/messages")).await.json["read_seq"],
        reply
    );
}
