//! Tests of a conversation's own copy, commits and getting a project, over HTTP with the real git.

use std::path::{Path, PathBuf};

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::copies::drop_before;
use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

fn sh(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_owned();
    assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
    text(&out.stdout)
}

/// Someone signed in, a Bot, and a repository with one commit named after the test: copies of it
/// go into the real home folder, and are taken away by [`Mine`].
async fn signed_in(name: &str) -> (Client, AppState, i64, Mine) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let b = c.post("/api/bots", json!({"name": "寫手"})).await.json["id"].clone();
    let app = anybot_store::scratch::path("server-repo", name).join(format!("test-{name}"));
    std::fs::create_dir_all(&app).unwrap();
    let app = app.canonicalize().unwrap();
    sh(&app, &["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "T"), ("user.email", "t@example.com")] {
        sh(&app, &["config", key, value]);
    }
    std::fs::write(app.join("a.txt"), "one\n").unwrap();
    sh(&app, &["add", "."]);
    sh(&app, &["commit", "-qm", "first"]);
    (c, state, b.as_i64().unwrap(), Mine(app, Vec::new()))
}

/// The repository, and the copies to take away when the test is over.
struct Mine(PathBuf, Vec<PathBuf>);

impl Drop for Mine {
    fn drop(&mut self) {
        for dir in &self.1 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// A conversation in a copy of its own.
async fn copy(c: &mut Client, b: i64, mine: &mut Mine) -> (i64, PathBuf) {
    let body = json!({ "project": mine.0, "own": true });
    let t = c.post(&format!("/api/bots/{b}/threads"), body).await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.json);
    let dir = PathBuf::from(t.json["project"].as_str().unwrap());
    mine.1.push(dir.clone());
    (t.json["id"].as_i64().unwrap(), dir)
}

// INV-work-6
#[tokio::test]
async fn conversations_with_a_copy_of_their_own_commit_there_and_are_listed_with_the_project() {
    let (mut c, _, b, mut mine) = signed_in("repo_copies").await;
    let (one, dir) = copy(&mut c, b, &mut mine).await;
    let (_, other) = copy(&mut c, b, &mut mine).await;
    assert_ne!(dir, other);
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    std::fs::write(dir.join("b.txt"), "new\n").unwrap();

    let url = format!("/api/threads/{one}/repo");
    let s = c.get(&url).await.json;
    assert_eq!(s["files"], json!(["a.txt", "b.txt"]), "{s}");
    assert_eq!((&s["own"], &s["github"]), (&json!(true), &Value::Null));
    let empty = json!({ "message": " ", "files": ["a.txt"] });
    let r = c.post(&format!("{url}/commit"), empty).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let body = json!({ "message": "fix a", "files": ["a.txt"] });
    let r = c.post(&format!("{url}/commit"), body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(c.get(&url).await.json["files"], json!(["b.txt"]));
    assert_eq!(sh(&dir, &["log", "-1", "--format=%s"]), "fix a");
    assert_eq!(sh(&mine.0, &["log", "--format=%s"]), "first");
    let r = c.post(&format!("{url}/commit"), body).await;
    assert_eq!(r.json["code"], "repo_nothing");
    let r = c.get(&format!("{url}/pull")).await;
    assert_eq!(r.json["code"], "repo_no_github");
    let r = c
        .post(&format!("{url}/pull"), json!({ "title": "x" }))
        .await;
    assert_eq!(r.json["code"], "repo_no_github");

    let list = c.get("/api/projects").await.json;
    let projects = list["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 1, "{list}");
    assert_eq!(
        (&projects[0]["dir"], &projects[0]["git"]),
        (&json!(mine.0), &json!(true))
    );
    let own = projects[0]["threads"].as_array().unwrap().iter();
    assert!(own.clone().count() == 2 && own.clone().all(|t| t["own"] == true));
}

// INV-work-6
#[tokio::test]
async fn a_copy_is_taken_away_after_its_conversation_unless_work_would_be_lost() {
    let (mut c, state, b, mut mine) = signed_in("repo_left").await;
    let (one, clean) = copy(&mut c, b, &mut mine).await;
    let (two, dirty) = copy(&mut c, b, &mut mine).await;
    let (_, used) = copy(&mut c, b, &mut mine).await;
    std::fs::write(dirty.join("b.txt"), "work\n").unwrap();
    for t in [one, two] {
        c.send(Method::DELETE, &format!("/api/threads/{t}"), None, &[])
            .await;
    }
    super::drop_left_copies(&state).await;
    assert!(clean.exists(), "the conversation can still be brought back");
    drop_before(&state, i64::MAX - 1).await;
    assert!(!clean.exists());
    assert!(dirty.join("b.txt").is_file() && used.exists());
    assert!(mine.0.join("a.txt").is_file());
}

#[tokio::test]
async fn folders_without_git_and_addresses_that_are_not_of_github_are_refused() {
    let (mut c, _, b, mine) = signed_in("repo_refused").await;
    let plain = anybot_store::scratch::path("server-repo", "plain");
    std::fs::create_dir_all(&plain).unwrap();
    sh(&plain, &["init", "-q"]);
    let body = json!({ "project": plain, "own": true });
    let r = c.post(&format!("/api/bots/{b}/threads"), body).await;
    assert_eq!(
        (r.status, &r.json["code"]),
        (StatusCode::CONFLICT, &json!("repo_empty"))
    );
    for url in ["", "https://example.com/a/b", "--upload-pack=x"] {
        let r = c.post("/api/projects/clone", json!({ "url": url })).await;
        assert_eq!(r.json["code"], "repo_bad_url", "{url}");
    }
    let t = c.post(&format!("/api/bots/{b}/threads"), json!({})).await;
    let r = c.get(&format!("/api/threads/{}/repo", t.json["id"])).await;
    assert_eq!(r.json["code"], "project_none");
    assert!(mine.1.is_empty());
}

// INV-help-2
#[tokio::test]
async fn the_agent_lends_its_helpers_copies_of_a_project_and_takes_their_changes_back() {
    let (_, state, _, mut mine) = signed_in("repo_lend").await;
    std::fs::write(mine.0.join("b.txt"), "mine\n").unwrap();
    let copies = state.agent().toolbox().copies().clone();
    let (one, two) = (copies.lend(&mine.0).await, copies.lend(&mine.0).await);
    let (one, two) = (one.unwrap(), two.unwrap());
    mine.1.extend([one.dir().to_owned(), two.dir().to_owned()]);
    std::fs::write(one.dir().join("a.txt"), "one's\n").unwrap();
    std::fs::write(two.dir().join("c.txt"), "two's\n").unwrap();
    let (a, c) = tokio::join!(one.bring_back(&mine.0), two.bring_back(&mine.0));
    assert_eq!(a.unwrap(), [mine.0.join("a.txt")]);
    assert_eq!(c.unwrap(), [mine.0.join("c.txt")]);
    let read = |f: &str| std::fs::read_to_string(mine.0.join(f)).unwrap();
    assert_eq!(
        (read("a.txt"), read("b.txt")),
        ("one's\n".into(), "mine\n".into())
    );
    assert!(!mine.1[0].exists() && !mine.1[1].exists());
    assert!(copies.lend(Path::new("/")).await.is_err(), "no repository");
}

#[tokio::test]
async fn propose_refuses_while_a_bot_is_working_in_the_project() {
    let (mut c, state, b, mut mine) = signed_in("repo_propose_busy").await;
    let (one, _dir) = copy(&mut c, b, &mut mine).await;
    // a local server that accepts the model request and holds it open so the turn stays Running
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hold = tokio::spawn(async move {
        if let Ok((_sock, _)) = listener.accept().await {
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        }
    });
    let p = c
        .post(
            "/api/providers",
            json!({
                "name": "slow",
                "protocol": "openai",
                "base_url": format!("http://{addr}"),
                "api_key": "k"
            }),
        )
        .await;
    assert_eq!(p.status, StatusCode::OK, "{}", p.json);
    let pid = p.json["id"].as_i64().unwrap();
    c.send(
        Method::PUT,
        &format!("/api/bots/{b}"),
        Some(json!({ "provider_id": pid, "model": "m" })),
        &[],
    )
    .await;
    let r = c
        .post(
            &format!("/api/threads/{one}/messages"),
            json!({ "text": "hi", "client_id": "busy-1" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    for _ in 0..100 {
        if state.agent().state_of(one) != anybot_agent::ThreadState::Idle {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_ne!(state.agent().state_of(one), anybot_agent::ThreadState::Idle);
    let url = format!("/api/threads/{one}/repo/pull");
    let got = c.post(&url, json!({ "title": "wip" })).await;
    state.agent().stop(one);
    hold.abort();
    assert_eq!(
        (got.status, &got.json["code"]),
        (StatusCode::CONFLICT, &json!("project_busy"))
    );
}
