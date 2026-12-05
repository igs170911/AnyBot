//! Browsing a Bot's work folder.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::Client;

async fn rig(name: &str) -> (Client, i64, std::path::PathBuf) {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    // next to the data folder, not inside it: AnyBot's own data is never shown
    let data = c.db.path().parent().unwrap().to_path_buf();
    let work = std::path::PathBuf::from(format!("{}-work", data.display()));
    anybot_store::scratch::track(&work);
    std::fs::create_dir_all(work.join("sub")).unwrap();
    std::fs::write(work.join("note.txt"), "made by the bot").unwrap();
    std::fs::write(work.join("sub/deep.md"), "# deep").unwrap();
    let bot = c.post("/api/bots", json!({"name": "Browse"})).await;
    let id = bot.json["id"].as_i64().unwrap();
    let r = c
        .send(
            Method::PUT,
            &format!("/api/settings/bot.work_dir?bot={id}"),
            Some(json!({"value": work.to_str().unwrap()})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    (c, id, work.canonicalize().unwrap())
}

// FR-out-12
#[tokio::test]
async fn lists_and_opens_files_inside_the_folder_only() {
    let (mut c, bot, _) = rig("workdir-list").await;
    let r = c.get(&format!("/api/workdir?bot={bot}")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let names: Vec<&str> = r.json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["sub", "note.txt"], "folders first");
    let sub = c.get(&format!("/api/workdir?bot={bot}&path=sub")).await;
    assert_eq!(sub.json["entries"][0]["name"], "deep.md");
    let f = c
        .get(&format!("/api/workdir/file?bot={bot}&path=note.txt"))
        .await;
    assert_eq!(f.text, "made by the bot");
    let out = c.get(&format!("/api/workdir?bot={bot}&path=..")).await;
    assert_eq!(out.status, StatusCode::BAD_REQUEST);
    let etc = c
        .get(&format!(
            "/api/workdir/file?bot={bot}&path=../../../../etc/passwd"
        ))
        .await;
    assert_eq!(etc.status, StatusCode::BAD_REQUEST);
    let off = c
        .get(&format!("/api/workdir?bot={bot}&machine=build"))
        .await;
    assert_eq!(off.status, StatusCode::CONFLICT);
    assert_eq!(
        c.get("/api/workdir?bot=999").await.status,
        StatusCode::NOT_FOUND
    );
}
