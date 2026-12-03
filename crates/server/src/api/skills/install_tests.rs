//! Tests of bringing skills in: every way in makes a card first, nothing is in
//! the library until 「install」 (FR-skill-6, NFR-skill-5).

use std::io::Write;

use axum::http::{Method, StatusCode};
use base64::Engine;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

use crate::test_support::{Client, temp_db};

const MD: &str = "---\nname: xlsx\ndescription: 做 Excel\n---\nbody";

async fn login(name: &str) -> Client {
    let mut c = Client::new(temp_db(name));
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

fn zip_of(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in entries {
        w.start_file(*name, SimpleFileOptions::default()).unwrap();
        w.write_all(data.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

async fn library(c: &mut Client) -> Vec<Value> {
    c.get("/api/skills").await.json["skills"]
        .as_array()
        .unwrap()
        .clone()
}

/// The card was made, nothing is in the library, then 「install」 puts it there.
async fn card_then_install(c: &mut Client, card: Value, name: &str) {
    assert_eq!(card["name"], name);
    assert!(
        card["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "SKILL.md")
    );
    assert!(
        library(c).await.is_empty(),
        "nothing before the user presses install"
    );
    let id = card["id"].as_i64().unwrap();
    let r = c
        .post(&format!("/api/skills/pending/{id}/install"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let list = library(c).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["name"], name);
}

// FR-skill-5, FR-skill-6, NFR-skill-5
#[tokio::test]
async fn an_uploaded_zip_waits_for_the_card() {
    let mut c = login("skills_zip").await;
    let z = zip_of(&[("xlsx/SKILL.md", MD), ("xlsx/scripts/run.py", "print(1)")]);
    let r = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", z)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["scripts"], 1);
    card_then_install(&mut c, r.json, "xlsx").await;
}

// FR-skill-5, FR-skill-6, NFR-skill-5
#[tokio::test]
async fn an_uploaded_folder_waits_for_the_card() {
    let mut c = login("skills_folder").await;
    let b64 = |s: &str| base64::engine::general_purpose::STANDARD.encode(s);
    let body = json!({"files": [
        {"path": "xlsx/SKILL.md", "data": b64(MD)},
        {"path": "xlsx/references/a.md", "data": b64("ref")},
    ]});
    let r = c.post("/api/skills/pending/folder", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    card_then_install(&mut c, r.json, "xlsx").await;
}

// NFR-skill-4
#[tokio::test]
async fn a_zip_with_a_path_that_climbs_out_is_refused_and_says_why() {
    let mut c = login("skills_zip_bad").await;
    let z = zip_of(&[("SKILL.md", MD), ("../x", "boom")]);
    let r = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", z)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "skill_bad_path");
    assert_eq!(r.json["params"]["path"], "../x");
    assert!(r.json["error"].as_str().unwrap().contains("../x"));
    assert!(library(&mut c).await.is_empty());
    assert_eq!(
        c.get("/api/skills/pending/1").await.status,
        StatusCode::NOT_FOUND
    );
    let r = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", b"nope".to_vec())
        .await;
    assert_eq!(r.json["code"], "skill_zip_bad");
}

// FR-skill-6, FR-skill-4
#[tokio::test]
async fn the_card_of_an_existing_name_shows_versions_and_what_differs() {
    let mut c = login("skills_card_update").await;
    for body in ["one", "two"] {
        let z = zip_of(&[("SKILL.md", &MD.replace("body", body))]);
        let r = c
            .send_bytes(Method::POST, "/api/skills/pending/zip", z)
            .await;
        if body == "two" {
            assert_eq!(r.json["update"]["from"], 1);
            assert_eq!(r.json["update"]["to"], 2);
            let ch = &r.json["update"]["changes"][0];
            assert_eq!(
                (ch["path"].as_str(), ch["kind"].as_str()),
                (Some("SKILL.md"), Some("changed"))
            );
            assert!(ch["lines"].as_array().unwrap().contains(&json!("+ two")));
        } else {
            assert!(r.json["update"].is_null());
        }
        let id = r.json["id"].as_i64().unwrap();
        c.post(&format!("/api/skills/pending/{id}/install"), json!({}))
            .await;
    }
    assert_eq!(library(&mut c).await[0]["version"], 2);
}

#[tokio::test]
async fn a_file_can_be_read_a_card_dropped_and_a_missing_one_is_404() {
    let mut c = login("skills_card_file").await;
    let z = zip_of(&[("SKILL.md", MD), ("scripts/run.py", "print(1)")]);
    let r = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", z)
        .await;
    let id = r.json["id"].as_i64().unwrap();
    let f = c
        .get(&format!(
            "/api/skills/pending/{id}/file?path=scripts/run.py"
        ))
        .await;
    assert_eq!(f.json["text"], "print(1)");
    let gone = c
        .get(&format!("/api/skills/pending/{id}/file?path=nope"))
        .await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    let d = c
        .send(
            Method::DELETE,
            &format!("/api/skills/pending/{id}"),
            None,
            &[],
        )
        .await;
    assert_eq!(d.status, StatusCode::OK);
    assert_eq!(
        c.get(&format!("/api/skills/pending/{id}")).await.status,
        StatusCode::NOT_FOUND
    );
    let i = c
        .post(&format!("/api/skills/pending/{id}/install"), json!({}))
        .await;
    assert_eq!(i.status, StatusCode::NOT_FOUND);
    assert!(library(&mut c).await.is_empty());
}

#[tokio::test]
async fn installing_needs_login() {
    let mut c = Client::fresh("skills_install_login");
    assert_eq!(
        c.get("/api/skills/pending/1").await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", Vec::new())
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}
