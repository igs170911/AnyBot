//! LibreOffice found, run and not found; the text fallback.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anybot_store::Target;
use axum::http::StatusCode;
use serde_json::json;

use super::super::tests::{add, login};
use super::*;

const DECK: &[u8] = include_bytes!("../../../tests/fixtures/deck.pptx");
const PAGES: &[u8] = include_bytes!("../../../tests/fixtures/pages.pdf");

/// A program that acts like `soffice --convert-to pdf`: it copies `pdf` to `<outdir>/<input name>.pdf`.
fn fake_soffice(dir: &Path, name: &str, pdf: &Path, exit: i32) -> PathBuf {
    let script = dir.join(name);
    let body = format!(
        "#!/bin/sh\nwhile [ $# -gt 1 ]; do if [ \"$1\" = \"--outdir\" ]; then out=\"$2\"; fi; shift; done\n\
         base=$(basename \"$1\"); cp '{}' \"$out/${{base%.*}}.pdf\"; exit {exit}\n",
        pdf.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

async fn set_cmd(c: &crate::test_support::Client, value: &str) {
    c.db.set_setting("files.office_command", Target::System, json!(value), "test")
        .await
        .unwrap();
}

// FR-out-6
#[tokio::test]
async fn without_libreoffice_a_deck_is_listed_slide_by_slide() {
    let mut c = login("office-off").await;
    set_cmd(&c, "off").await;
    let id = add(&c, "deck.pptx", DECK).await;
    let r = c.get(&format!("/api/files/{id}/content?office=1")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["pdf"], false);
    assert_eq!(r.json["reason"], "no_converter");
    assert_eq!(r.json["slides"][0]["title"], "Quarterly review");
    assert_eq!(r.json["slides"][1]["lines"][0], "Revenue grew 12 percent");
    // the converted PDF is not there to ask for
    let p = c.get(&format!("/api/files/{id}/content?office=pdf")).await;
    assert_eq!(p.status, StatusCode::NOT_FOUND);
    // an old binary format has no text to list
    let doc = add(&c, "old.doc", b"\xd0\xcf\x11\xe0 not really").await;
    let r = c.get(&format!("/api/files/{doc}/content?office=1")).await;
    assert!(r.json["slides"].is_null());
}

// FR-out-6
#[tokio::test]
async fn with_libreoffice_the_pdf_is_made_once_and_kept() {
    let mut c = login("office-on").await;
    let dir = c.db.path().parent().unwrap().to_path_buf();
    let pdf = dir.join("made.pdf");
    std::fs::write(&pdf, PAGES).unwrap();
    let counter = dir.join("runs");
    let script = fake_soffice(&dir, "soffice-fake", &pdf, 0);
    // count the runs
    let body = std::fs::read_to_string(&script).unwrap();
    std::fs::write(
        &script,
        body.replace("cp ", &format!("echo x >> '{}'; cp ", counter.display())),
    )
    .unwrap();
    set_cmd(&c, script.to_str().unwrap()).await;
    let id = add(&c, "deck.pptx", DECK).await;
    for _ in 0..2 {
        let r = c.get(&format!("/api/files/{id}/content?office=1")).await;
        assert_eq!(r.json["pdf"], true);
    }
    let p = c.get(&format!("/api/files/{id}/content?office=pdf")).await;
    assert_eq!(p.status, StatusCode::OK);
    assert_eq!(p.headers["content-type"], "application/pdf");
    assert!(p.text.starts_with("%PDF"));
    assert_eq!(std::fs::read_to_string(counter).unwrap().lines().count(), 1);
}

// FR-out-6
#[tokio::test]
async fn a_conversion_that_fails_falls_back_to_the_text() {
    let mut c = login("office-fail").await;
    let dir = c.db.path().parent().unwrap().to_path_buf();
    let pdf = dir.join("none.pdf");
    std::fs::write(&pdf, b"x").unwrap();
    set_cmd(
        &c,
        fake_soffice(&dir, "soffice-bad", &pdf, 3).to_str().unwrap(),
    )
    .await;
    let id = add(&c, "deck.pptx", DECK).await;
    let r = c.get(&format!("/api/files/{id}/content?office=1")).await;
    assert_eq!(r.json["pdf"], false);
    assert_eq!(r.json["reason"], "failed");
    assert_eq!(r.json["slides"][2]["title"], "Thank you");
}

#[test]
fn finds_the_first_converter_in_the_given_folders() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/office-find");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(find_in(std::slice::from_ref(&dir)).is_none());
    fake_soffice(&dir, "libreoffice", &dir.join("x"), 0);
    assert_eq!(
        find_in(std::slice::from_ref(&dir)),
        Some(dir.join("libreoffice"))
    );
    fake_soffice(&dir, "soffice", &dir.join("x"), 0);
    assert_eq!(
        find_in(std::slice::from_ref(&dir)),
        Some(dir.join("soffice"))
    );
    assert!(is_office("a.PPTX") && is_office("b.odt") && !is_office("c.docx"));
}

// FR-out-6
#[tokio::test]
async fn a_zip_is_listed_by_the_server() {
    let mut c = login("zip-list").await;
    let id = add(
        &c,
        "bundle.zip",
        include_bytes!("../../../tests/fixtures/bundle.zip"),
    )
    .await;
    let r = c.get(&format!("/api/files/{id}/content?zip=1")).await;
    assert_eq!(r.json["total"], 4);
    assert_eq!(r.json["entries"][1]["name"], "src/main.rs");
    let bad = add(&c, "bad.zip", b"nope").await;
    let r = c.get(&format!("/api/files/{bad}/content?zip=1")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}
