//! Tests of the 「寫程式」 page's API.

use std::path::PathBuf;

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::Client;

async fn login(name: &str) -> (Client, i64) {
    let mut c = Client::fresh(name);
    let r = c.post("/api/auth/setup", json!({"password": "longenough"}));
    assert_eq!(r.await.status, StatusCode::OK);
    let b = c.post("/api/bots", json!({"name": "寫手"})).await;
    let id = b.json["id"].as_i64().unwrap();
    (c, id)
}

fn folder(name: &str) -> PathBuf {
    let dir = anybot_store::scratch::path("server-projects", name);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

#[tokio::test]
async fn a_conversation_opens_in_a_project_and_is_listed_under_it() {
    let (mut c, b) = login("projects_open").await;
    let dir = folder("open/app");
    std::fs::write(dir.join("a.txt"), "mine").unwrap();
    let threads = format!("/api/bots/{b}/threads");
    let t = c.post(&threads, json!({ "project": dir })).await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.json);
    assert_eq!(t.json["project"], json!(dir));
    let plain = c.post(&threads, json!({})).await.json;
    assert_eq!(plain["project"], json!(null));

    let list = c.get("/api/projects").await.json;
    let projects = list["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 1, "{list}");
    let name = dir.file_name().unwrap().to_str().unwrap();
    assert_eq!(projects[0]["name"], name);
    assert_eq!(projects[0]["there"], true);
    assert_eq!(projects[0]["threads"][0]["id"], t.json["id"]);

    // a file it names is read from the project; without the conversation, from the Bot's folder
    let id = &t.json["id"];
    let file = format!("/api/workdir/file?bot={b}&path=a.txt");
    let seen = c.get(&format!("{file}&thread={id}")).await;
    assert_eq!(seen.status, StatusCode::OK);
    assert_eq!(c.get(&file).await.status, StatusCode::NOT_FOUND);
    let out = format!("/api/workdir/file?bot={b}&thread={id}&path=../../x");
    assert_eq!(c.get(&out).await.status, StatusCode::BAD_REQUEST);

    std::fs::remove_dir_all(&dir).unwrap();
    let list = c.get("/api/projects").await.json;
    assert_eq!(list["projects"][0]["there"], false);
}

#[tokio::test]
async fn folders_that_cannot_be_a_project_are_refused() {
    let (mut c, b) = login("projects_refused").await;
    let threads = format!("/api/bots/{b}/threads");
    let own = anybot_files::data_dir(&c.db).display().to_string();
    let file = folder("refused").join("f.txt");
    std::fs::write(&file, "x").unwrap();
    let file = file.display().to_string();
    for (dir, code) in [
        ("/no/such/folder", "project_missing"),
        ("", "project_missing"),
        (&file, "project_missing"),
        (&own, "project_own"),
        ("/", "project_wide"),
        ("~", "project_wide"),
    ] {
        let r = c.post(&threads, json!({ "project": dir })).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{dir}");
        assert_eq!(r.json["code"], code, "{dir}");
    }
    assert_eq!(c.get("/api/projects").await.json["projects"], json!([]));
}

#[tokio::test]
async fn the_folders_inside_one_are_listed_without_hidden_ones() {
    let (mut c, _) = login("projects_look").await;
    let dir = folder("look");
    for d in ["b", "A", ".git"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join("file"), "").unwrap();
    let look = format!("/api/projects/folders?path={}", dir.display());
    let r = c.get(&look).await.json;
    assert_eq!(r["folders"], json!(["A", "b"]));
    assert_eq!(r["path"], json!(dir));
    assert_eq!(r["up"], json!(dir.parent().unwrap()));
    assert_eq!(r["ready"], true);
    let home = c.get("/api/projects/folders").await.json;
    assert_eq!(home["ready"], false, "the home folder is not a project");
    let none = c.get("/api/projects/folders?path=/no/such").await;
    assert_eq!(none.json["code"], "project_missing");
}

#[tokio::test]
async fn a_project_can_have_a_command_that_runs_after_changes() {
    let (mut c, b) = login("projects_check").await;
    let dir = folder("check/app");
    let threads = format!("/api/bots/{b}/threads");
    c.post(&threads, json!({ "project": dir })).await;
    let set = |command: &str| json!({ "dir": dir, "command": command });
    let r = c
        .send(
            Method::PUT,
            "/api/projects/check",
            Some(set(" npm test ")),
            &[],
        )
        .await;
    assert_eq!(r.json["command"], "npm test", "{}", r.json);
    let list = c.get("/api/projects").await.json;
    assert_eq!(list["projects"][0]["check"], "npm test");
    for bad in ["a\nb".to_owned(), "x".repeat(501)] {
        let r = c
            .send(Method::PUT, "/api/projects/check", Some(set(&bad)), &[])
            .await;
        assert_eq!(r.json["code"], "project_check_line");
    }
    c.send(Method::PUT, "/api/projects/check", Some(set("")), &[])
        .await;
    let list = c.get("/api/projects").await.json;
    assert_eq!(list["projects"][0]["check"], json!(null));
    let home = json!({ "dir": "~", "command": "ls" });
    let r = c
        .send(Method::PUT, "/api/projects/check", Some(home), &[])
        .await;
    assert_eq!(r.json["code"], "project_wide");
}
