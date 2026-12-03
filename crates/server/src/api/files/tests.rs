//! The files API: listing, details, serving, and the two ticks.

use anybot_store::NewFile;
use axum::http::{StatusCode, header};
use serde_json::json;

use crate::test_support::Client;

pub(super) async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

pub(super) async fn add(c: &Client, name: &str, data: &[u8]) -> String {
    let src = c.db.path().parent().unwrap().join(format!("src-{name}"));
    std::fs::write(&src, data).unwrap();
    let f = NewFile {
        name: name.into(),
        bot_id: 1,
        thread_id: Some(3),
        machine: "host".into(),
    };
    c.db.import_file(src, f, true).await.unwrap().id
}

// NFR-out-3
#[tokio::test]
async fn files_need_login_and_have_random_ids() {
    let mut c = login("files-login").await;
    let id = add(&c, "a.txt", b"hello").await;
    assert_eq!(id.len(), 32);
    let mut other = c.another();
    assert_eq!(
        other.get("/api/files").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        other.get(&format!("/api/files/{id}/content")).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(c.get("/api/files/nope").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_filters_and_pages() {
    let mut c = login("files-list").await;
    for i in 0..5 {
        add(
            &c,
            &format!("pic{i}.png"),
            &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
        )
        .await;
        add(&c, &format!("note{i}.md"), b"# hi").await;
    }
    let all = c.get("/api/files?limit=4").await;
    assert_eq!(all.json["files"].as_array().unwrap().len(), 4);
    let next = all.json["next"].as_i64().unwrap();
    let rest = c.get(&format!("/api/files?after={next}&limit=100")).await;
    assert_eq!(rest.json["files"].as_array().unwrap().len(), 6);
    assert!(rest.json["next"].is_null());
    let imgs = c.get("/api/files?kind=image").await;
    assert_eq!(imgs.json["files"].as_array().unwrap().len(), 5);
    let found = c.get("/api/files?q=note3").await;
    assert_eq!(found.json["files"][0]["name"], "note3.md");
    let none = c.get("/api/files?bot=99").await;
    assert!(none.json["files"].as_array().unwrap().is_empty());
    let f = &imgs.json["files"][0];
    assert_eq!(f["sha12"].as_str().unwrap().len(), 12);
    assert_eq!(f["viewed"], false);
}

// FR-out-6, NFR-out-3
#[tokio::test]
async fn opening_makes_the_second_tick_and_html_is_boxed_in() {
    let mut c = login("files-view").await;
    let id = add(&c, "page.html", b"<script>fetch('/api/bots')</script>").await;
    // a thumbnail-style read is not a view
    let r = c.get(&format!("/api/files/{id}/content")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        c.get(&format!("/api/files/{id}")).await.json["file"]["viewed"],
        false
    );
    let csp = r.headers[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(csp.starts_with("sandbox;") && csp.contains("default-src 'none'"));
    assert_eq!(r.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    // opening it does
    c.get(&format!("/api/files/{id}/content?view=1")).await;
    let d = c.get(&format!("/api/files/{id}")).await;
    assert_eq!(d.json["file"]["viewed"], true);
    assert_eq!(d.json["views"].as_array().unwrap().len(), 1);
    // a download is a save, never shown
    let dl = c.get(&format!("/api/files/{id}/content?download=1")).await;
    assert!(
        dl.headers[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .starts_with("attachment;")
    );
    assert_eq!(dl.headers[header::CONTENT_TYPE], "application/octet-stream");
    // the bot hears of it once
    let ev = c.db.read_since(0, 100).await.unwrap();
    assert_eq!(
        ev.iter().filter(|e| e.data.kind == "file.viewed").count(),
        1
    );
}

// NFR-out-5
#[tokio::test]
async fn same_content_twice_is_one_copy_of_space() {
    let mut c = login("files-space").await;
    add(&c, "a.txt", b"0123456789").await;
    add(&c, "b.txt", b"0123456789").await;
    let u = c.get("/api/files/usage").await;
    assert_eq!(
        (u.json["bytes"].as_i64(), u.json["files"].as_i64()),
        (Some(10), Some(2))
    );
    assert_eq!(u.json["biggest"][0]["bytes"], 10);
}

#[tokio::test]
async fn workbook_comes_back_as_a_table() {
    let mut c = login("files-table").await;
    let id = add(
        &c,
        "b.xlsx",
        include_bytes!("../../../tests/fixtures/book.xlsx"),
    )
    .await;
    let r = c
        .get(&format!("/api/files/{id}/content?table=1&sheet=1"))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let v = r.json;
    assert_eq!(v["sheets"], json!(["Sales", "Notes"]));
    assert_eq!(v["rows"][0], json!(["hello"]));
    let txt = add(&c, "t.txt", b"hi").await;
    let r = c.get(&format!("/api/files/{txt}/content?table=1")).await;
    assert_eq!(r.text, "hi");
    let bad = add(&c, "bad.xlsx", b"nope").await;
    let r = c.get(&format!("/api/files/{bad}/content?table=1")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

// FR-out-6, NFR-out-3
#[tokio::test]
async fn svg_is_a_picture_that_cannot_run_a_script() {
    let mut c = login("files-svg").await;
    let id = add(
        &c,
        "logo.svg",
        b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>",
    )
    .await;
    let r = c.get(&format!("/api/files/{id}/content?view=1")).await;
    assert_eq!(r.headers[header::CONTENT_TYPE], "image/svg+xml");
    let csp = r.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(csp.starts_with("sandbox;") && csp.contains("default-src 'none'"));
    let mov = add(&c, "clip.mov", b"\0\0\0\x14ftypqt  \0\0\0\0\0").await;
    let r = c.get(&format!("/api/files/{mov}/content?view=1")).await;
    assert_eq!(r.headers[header::CONTENT_TYPE], "video/quicktime");
}
