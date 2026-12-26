//! Tests of reading what a conversation changed and of going back, through a real turn.

use std::path::PathBuf;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::test_support::Client;

/// A conversation in a project with one file, and the message whose turn is over.
async fn talked(name: &str) -> (Client, i64, u64, PathBuf) {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let b = c.post("/api/bots", json!({"name": "寫手"})).await.json["id"].clone();
    let dir = anybot_store::scratch::path("server-changes", name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "old\n").unwrap();
    let made = c
        .post(&format!("/api/bots/{b}/threads"), json!({ "project": dir }))
        .await;
    let t = made.json["id"].as_i64().unwrap();
    // the Bot has no model: the turn starts, says so, and ends
    let said = json!({ "text": "改一下", "client_id": "c1" });
    let r = c.post(&format!("/api/threads/{t}/messages"), said).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    // the snapshot of the end comes a moment after the turn is over
    for _ in 0..400 {
        let kept = c.db.thread_events_of_kind(t, "project.kept", 0, u64::MAX);
        if kept.await.unwrap().len() == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let items = c.get(&format!("/api/threads/{t}/messages")).await.json["items"].clone();
    let seq = first(&items, "user")["seq"].as_u64().unwrap();
    (c, t, seq, dir)
}

fn first<'a>(items: &'a Value, kind: &str) -> &'a Value {
    let mut all = items.as_array().unwrap().iter();
    all.find(|i| i["kind"] == kind).unwrap_or(&Value::Null)
}

#[tokio::test]
async fn a_changed_project_is_read_put_back_and_brought_forward_again() {
    let (mut c, t, seq, dir) = talked("changes_back").await;
    std::fs::write(dir.join("a.txt"), "new\n").unwrap();
    let got = c.get(&format!("/api/threads/{t}/changes")).await;
    assert_eq!(got.status, StatusCode::OK, "{}", got.json);
    let file = &got.json["files"][0];
    assert_eq!(
        (&file["path"], &file["how"]),
        (&json!("a.txt"), &json!("changed"))
    );
    assert_eq!(file["patch"], "@@ -1 +1 @@\n-old\n+new\n");

    // no turn did this: it is the person's, and stays unless they name it
    let plan = c.get(&format!("/api/threads/{t}/rewind/{seq}")).await.json;
    assert_eq!(plan["yours"], json!(["a.txt"]), "{plan}");
    let url = format!("/api/threads/{t}/rewind");
    let kept = c.post(&url, json!({ "seq": seq })).await.json;
    assert_eq!((&kept["files"], &kept["event"]), (&json!([]), &Value::Null));
    let done = c
        .post(&url, json!({ "seq": seq, "also": ["a.txt"] }))
        .await
        .json;
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old\n");
    let items = c.get(&format!("/api/threads/{t}/messages")).await.json["items"].clone();
    let line = first(&items, "notice")["text"].as_str().unwrap().to_owned();
    assert!(
        line.contains("project_rewound") && line.contains('1'),
        "{line}"
    );

    let url = format!("/api/threads/{t}/rewind/undo");
    let r = c.post(&url, json!({ "event": done["event"] })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "new\n");
    let r = c.post(&url, json!({ "event": done["event"] })).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "only once");
}

#[tokio::test]
async fn what_cannot_be_shown_or_put_back_says_why() {
    let (mut c, t, seq, dir) = talked("changes_not").await;
    let r = c
        .get(&format!("/api/threads/{t}/rewind/{}", seq + 1000))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "project_not_kept");
    std::fs::remove_dir_all(&dir).unwrap();
    let r = c.get(&format!("/api/threads/{t}/changes")).await;
    assert_eq!(r.json["code"], "project_none");
}

// INV-review-2
#[tokio::test]
async fn what_a_review_marked_is_listed_until_it_is_put_away() {
    let (mut c, t, _, _) = talked("changes_review").await;
    let url = format!("/api/threads/{t}/review");
    assert_eq!(c.get(&url).await.json, json!([]));
    let mark = json!({ "path": "a.txt", "gone": false, "no": 1, "code": "new", "text": "少一行" });
    for (kind, body) in [("review.started", json!({})), ("review.mark", mark)] {
        let mut e = anybot_store::NewEvent::new(kind, "bot", body.to_string());
        e.thread_id = Some(t);
        c.db.append(e).await.unwrap();
    }
    let got = c.get(&url).await.json;
    assert_eq!(
        (&got[0]["path"], &got[0]["text"]),
        (&json!("a.txt"), &json!("少一行"))
    );
    let seq = got[0]["seq"].as_u64().unwrap();
    let r = c
        .send(Method::DELETE, &format!("{url}/{seq}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(c.get(&url).await.json, json!([]));
}
