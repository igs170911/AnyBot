//! Tests of the storage report.

use axum::http::StatusCode;
use serde_json::json;

use super::{measure, size_of};
use crate::test_support::Client;

fn put(dir: &std::path::Path, name: &str, bytes: usize) {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, vec![b'x'; bytes]).unwrap();
}

// FR-set-25
#[test]
fn each_part_is_counted_once_and_the_rest_is_other() {
    let dir = std::env::temp_dir().join(format!("anybot-storage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    put(&dir, "anybot.db", 100);
    put(&dir, "anybot.db-wal", 20);
    put(&dir, "files/ab/one.bin", 1000);
    put(&dir, "files/two.bin", 500);
    put(&dir, "tool-output/x.txt", 7);
    put(&dir, "blobs/ab/abcd", 5);
    put(&dir, "file-backups/y", 3);
    put(&dir, "logs/anybot.log", 11);
    put(&dir, "master.key", 64);
    let (parts, total) = measure(&dir);
    let get = |id: &str| parts.iter().find(|p| p.0 == id).map(|p| p.1);
    assert_eq!(get("database"), Some(120));
    assert_eq!(get("files"), Some(1500));
    assert_eq!(get("outputs"), Some(12));
    assert_eq!(get("temp"), Some(3));
    assert_eq!(get("logs"), Some(11));
    assert_eq!(get("backups"), Some(0));
    assert_eq!(get("other"), Some(64));
    assert_eq!(total, 120 + 1500 + 12 + 3 + 11 + 64);
    assert_eq!(parts.iter().map(|p| p.1).sum::<u64>(), total);
    assert_eq!(size_of(&dir.join("missing")), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

// FR-set-25
#[tokio::test]
async fn the_api_names_the_folder_and_lists_the_parts() {
    let mut c = Client::fresh("storage_api");
    assert_eq!(
        c.get("/api/system/storage").await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = c.get("/api/system/storage").await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.json["path"].as_str().is_some_and(|p| !p.is_empty()));
    let ids: Vec<&str> = r.json["parts"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "database", "files", "outputs", "backups", "browser", "temp", "logs", "other"
        ]
    );
    assert!(r.json["total"].as_u64().unwrap() > 0);
}

// NFR-sys-25
#[tokio::test]
async fn requests_are_logged_with_an_id_and_the_download_has_no_query_or_secret() {
    let mut c = Client::fresh("storage_logs");
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let id = r.headers["x-request-id"].to_str().unwrap().to_owned();
    let hit = c.get("/api/system/storage?token=hunter2").await;
    assert_eq!(hit.status, StatusCode::OK);
    let r = c.get("/api/system/logs").await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(
        r.headers["content-disposition"]
            .to_str()
            .unwrap()
            .contains("anybot-logs.txt")
    );
    assert!(
        r.text
            .contains(&format!("request id={id} POST /api/auth/setup status=200"))
    );
    assert!(r.text.contains("GET /api/system/storage status=200"));
    assert!(!r.text.contains("hunter2") && !r.text.contains("longenough"));
}
