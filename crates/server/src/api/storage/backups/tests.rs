//! Tests of the backup API: back up now, list, download, upload, restore.

use axum::http::{Method, StatusCode};
use http_body_util::BodyExt;
use serde_json::json;

use crate::AppState;
use crate::test_support::{Client, temp_db, vault_of};

const PASSWORD: &str = "longenough";
const CANARY: &str = "sk-canary-api-0123456789";

/// A logged-in client and the state behind it (to see a restart asked for).
async fn rig(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({ "password": PASSWORD }))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

/// Back up now, as the page does: started at once, then the list until it is done.
async fn backed_up(c: &mut Client) -> serde_json::Value {
    let r = c.post("/api/backups", json!({})).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.text);
    assert_eq!(r.json, json!({ "running": true }));
    for _ in 0..500 {
        let r = c.get("/api/backups").await;
        if r.json["running"] == false {
            return r.json;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the backup never ended");
}

// FR-set-23: back up now, see it in the list with how it went, download the same bytes
#[tokio::test]
async fn back_up_now_list_and_download() {
    let (mut c, _) = rig("backups-now").await;
    let r = c.get("/api/backups").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["items"].as_array().unwrap().len(), 0);
    assert!(r.json["last"].is_null());
    assert_eq!(r.json["running"], false);
    let done = backed_up(&mut c).await;
    let name = done["last"]["detail"]["name"].as_str().unwrap().to_owned();
    assert!(
        name.starts_with("anybot-") && name.ends_with(".db.zst"),
        "{name}"
    );
    let r = c.get("/api/backups").await;
    assert_eq!(r.json["items"][0]["name"], name.as_str());
    assert_eq!(r.json["last"]["ok"], true);
    assert_eq!(r.json["last"]["detail"]["auto"], false);
    let file = c.db.data_dir().join("backups").join(&name);
    let res = c.open(&format!("/api/backups/file/{name}"), &[]).await;
    assert_eq!(res.status(), StatusCode::OK);
    let got = res.into_body().collect().await.unwrap().to_bytes();
    // the download is one plain file that has its stored files in it, and no scratch file stays
    assert!(got.starts_with(b"SQLite format 3\0"));
    assert!(anybot_store::is_compressed(&file));
    assert!(std::fs::read_dir(c.db.data_dir()).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .contains("download")
    }));
    // only listed names: never a path
    let r = c.get("/api/backups/file/..%2F..%2Fanybot.db").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// FR-set-22: a folder that cannot be written: kept in the data folder instead, and said so
#[tokio::test]
async fn an_unwritable_folder_falls_back_to_the_data_folder() {
    let (mut c, _) = rig("backups-fallback").await;
    let blocker = c.db.data_dir().join("not-a-folder");
    std::fs::write(&blocker, b"x").unwrap();
    let bad = blocker.join("nas");
    let r = c
        .send(
            Method::PUT,
            "/api/settings/backup.dir",
            Some(json!({ "value": bad.display().to_string() })),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let done = backed_up(&mut c).await;
    assert_eq!(done["last"]["ok"], true);
    assert_eq!(
        done["last"]["detail"]["failed_dir"],
        bad.display().to_string()
    );
    assert_eq!(done["items"].as_array().unwrap().len(), 1);
    // a folder that is not a whole path is refused
    let r = c
        .send(
            Method::PUT,
            "/api/settings/backup.dir",
            Some(json!({ "value": "backups" })),
            &[],
        )
        .await;
    assert_eq!(r.json["code"], "backup_dir_bad");
}

// FR-set-24: a file that is not a backup is refused and nothing waits
#[tokio::test]
async fn junk_is_refused_on_upload() {
    let (mut c, _) = rig("backups-junk").await;
    let r = c
        .send_bytes(Method::POST, "/api/backups/upload", vec![9u8; 5000])
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "backup_not_db");
    let r = c
        .post("/api/backups/restore", json!({ "name": "upload" }))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// FR-set-24: on this computer: a backup of what is here first, then the restart
#[tokio::test]
async fn restoring_here_backs_up_first_and_restarts() {
    let (mut c, state) = rig("backups-here").await;
    let name = backed_up(&mut c).await["last"]["detail"]["name"]
        .as_str()
        .unwrap()
        .to_owned();
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let r = c
        .post("/api/backups/restore", json!({ "name": name }))
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.text);
    let data = c.db.data_dir();
    assert!(data.join("restore/ready").exists());
    assert!(!data.join("restore/master.key").exists());
    let names: Vec<String> = anybot_store::list_backups(&data.join("backups"))
        .into_iter()
        .map(|b| b.name)
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        state.run().restart_requested(),
    )
    .await
    .unwrap();
}

// FR-set-24, NFR-set-5: another computer's backup needs its recovery key; a wrong one changes nothing
#[tokio::test]
async fn another_computers_backup_needs_its_recovery_key() {
    let a = temp_db("backups-other-a");
    let va = vault_of(&a);
    va.put(&a, "k", CANARY).await.unwrap();
    let words = va.recovery_words(&a).await.unwrap();
    let made = a
        .backup_into(&a.data_dir().join("backups"), "a.db")
        .await
        .unwrap();
    let (mut c, state) = rig("backups-other-b").await;
    vault_of(&c.db).put(&c.db, "own", "x").await.unwrap();
    let wrong = vault_of(&c.db).recovery_words(&c.db).await.unwrap();
    let bytes = std::fs::read(&made.info.path).unwrap();
    let r = c
        .send_bytes(Method::POST, "/api/backups/upload", bytes)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["name"], "upload");
    let r = c
        .post("/api/backups/restore", json!({ "name": "upload" }))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "restore_need_key");
    let r = c
        .post(
            "/api/backups/restore",
            json!({ "name": "upload", "words": wrong }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "restore_wrong_key");
    assert!(!r.text.contains(&wrong));
    let data = c.db.data_dir();
    assert!(!data.join("restore").exists());
    assert!(!state.run().restart_wanted());
    let r = c
        .post(
            "/api/backups/restore",
            json!({ "name": "upload", "words": words }),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.text);
    assert!(data.join("restore/master.key").exists());
    // the words are written nowhere in the events
    let events = c.db.read_since(0, 10_000).await.unwrap();
    assert!(events.iter().all(|e| !e.data.body.contains(&words)));
}
