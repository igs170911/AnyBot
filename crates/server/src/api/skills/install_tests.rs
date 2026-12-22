//! Tests of bringing skills in: every way in makes a card first, nothing is in
//! the library until 「install」 (FR-skill-5, FR-skill-6, FR-skill-8, NFR-skill-5).

use std::io::Write;

use anybot_skills::Remote;
use anybot_skills::fake::FakeGithub;
use axum::http::{Method, StatusCode};
use base64::Engine;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

use crate::AppState;
use crate::test_support::{Client, temp_db, vault_of};

const MD: &str = "---\nname: xlsx\ndescription: 做 Excel\n---\nbody";

async fn login(name: &str, fake: Option<&FakeGithub>) -> Client {
    let db = temp_db(name);
    let scan = crate::ScanConfig {
        port: 1,
        lan: false,
    };
    let mut state = AppState::new(db.clone(), vault_of(&db)).with_scan(scan);
    if let Some(f) = fake {
        state = state.with_skill_remote(Remote::fake(&f.base));
    }
    let mut c = Client::with_state(db, state);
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

/// A market line that points at the fake GitHub.
async fn market_line(c: &Client) {
    let row = anybot_store::MarketRow {
        key: "o-art".into(),
        name: "algorithmic-art".into(),
        description: "d".into(),
        kind: "github".into(),
        reference: "o/r/skills/algorithmic-art".into(),
        latest_hash: String::new(),
        checked_ms: None,
    };
    c.db.market_put(row, 99).await.unwrap();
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
    let mut c = login("skills_zip", None).await;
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
    let mut c = login("skills_folder", None).await;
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
    let mut c = login("skills_zip_bad", None).await;
    let z = zip_of(&[("SKILL.md", MD), ("../x", "boom")]);
    let r = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", z)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "skill_path_outside");
    assert_eq!(r.json["params"]["path"], "../x");
    let said = r.json["error"].as_str().unwrap();
    assert!(said.contains("../x") && !said.contains("outside"), "{said}");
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

// FR-skill-5, FR-skill-6, NFR-skill-5
#[tokio::test]
async fn a_github_folder_waits_for_the_card() {
    let fake = FakeGithub::with_skill("xlsx", &[("SKILL.md", MD), ("scripts/run.py", "print(1)")])
        .await
        .unwrap();
    let mut c = login("skills_github", Some(&fake)).await;
    let r = c
        .post(
            "/api/skills/pending/github",
            json!({"source": "o/r/skills/xlsx"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["source"], "github");
    card_then_install(&mut c, r.json, "xlsx").await;
}

// FR-skill-5, FR-skill-6, NFR-skill-5
#[tokio::test]
async fn one_skill_md_address_waits_for_the_card() {
    let fake = FakeGithub::with_skill("xlsx", &[("SKILL.md", MD)])
        .await
        .unwrap();
    let mut c = login("skills_url", Some(&fake)).await;
    let url = format!("{}/o/r/main/skills/xlsx/SKILL.md", fake.base);
    let r = c
        .post("/api/skills/pending/github", json!({"source": url}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    card_then_install(&mut c, r.json, "xlsx").await;
}

// FR-skill-5, NFR-skill-2
#[tokio::test]
async fn a_rate_limit_and_a_strange_source_are_said_in_words() {
    let fake = FakeGithub::with_skill("xlsx", &[("SKILL.md", MD)])
        .await
        .unwrap();
    let mut c = login("skills_limit", Some(&fake)).await;
    *fake.limited.lock().unwrap() = true;
    let r = c
        .post(
            "/api/skills/pending/github",
            json!({"source": "o/r/skills/xlsx"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "skill_github_limited");
    assert!(r.json["error"].as_str().unwrap().contains("GitHub"));
    let r = c
        .post("/api/skills/pending/github", json!({"source": "hello"}))
        .await;
    assert_eq!(r.json["code"], "skill_source_unknown");
    assert!(library(&mut c).await.is_empty());
}

// FR-skill-6, FR-skill-4
#[tokio::test]
async fn the_card_of_an_existing_name_shows_versions_and_what_differs() {
    let mut c = login("skills_card_update", None).await;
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
    let mut c = login("skills_card_file", None).await;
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

// FR-skill-5, FR-skill-6, FR-skill-8, NFR-skill-5
#[tokio::test]
async fn a_market_skill_waits_for_the_card_and_then_shows_added() {
    let fake = FakeGithub::with_skill(
        "algorithmic-art",
        &[("SKILL.md", &MD.replace("xlsx", "algorithmic-art"))],
    )
    .await
    .unwrap();
    let mut c = login("skills_market", Some(&fake)).await;
    market_line(&c).await;
    let list = c.get("/api/skills/market").await.json["skills"]
        .as_array()
        .unwrap()
        .clone();
    let art = list.iter().find(|e| e["key"] == "o-art").unwrap();
    assert_eq!(art["state"], "new");
    let r = c
        .post("/api/skills/pending/market", json!({"key": "o-art"}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    card_then_install(&mut c, r.json, "algorithmic-art").await;
    let list = c.get("/api/skills/market").await.json["skills"]
        .as_array()
        .unwrap()
        .clone();
    let art = list.iter().find(|e| e["key"] == "o-art").unwrap();
    assert_eq!(art["state"], "added");
    let none = c
        .post("/api/skills/pending/market", json!({"key": "nope"}))
        .await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
}

// FR-skill-8
#[tokio::test]
async fn refreshing_the_market_shows_which_skills_have_an_update() {
    let fake = FakeGithub::with_skill(
        "algorithmic-art",
        &[("SKILL.md", &MD.replace("xlsx", "algorithmic-art"))],
    )
    .await
    .unwrap();
    let mut c = login("skills_market_update", Some(&fake)).await;
    market_line(&c).await;
    let r = c
        .post("/api/skills/pending/market", json!({"key": "o-art"}))
        .await;
    let id = r.json["id"].as_i64().unwrap();
    c.post(&format!("/api/skills/pending/{id}/install"), json!({}))
        .await;
    fake.put(
        "skills/algorithmic-art/SKILL.md",
        &MD.replace("xlsx", "algorithmic-art")
            .replace("body", "newer"),
    );
    let r = c.post("/api/skills/market/refresh", json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let list = r.json["skills"].as_array().unwrap();
    let art = list.iter().find(|e| e["key"] == "o-art").unwrap();
    assert_eq!(art["state"], "update");
}

#[tokio::test]
async fn installing_needs_login() {
    let mut c = Client::fresh("skills_install_login");
    assert_eq!(
        c.get("/api/skills/market").await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", Vec::new())
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

// FR-skill-18
#[tokio::test]
async fn changing_skill_md_on_the_card_makes_a_new_card_and_the_old_one_goes() {
    let mut c = login("skills_card_edit", None).await;
    let body = zip_of(&[("SKILL.md", MD)]);
    let card = c
        .send_bytes(Method::POST, "/api/skills/pending/zip", body)
        .await
        .json;
    let id = card["id"].as_i64().unwrap();
    let md = "---\nname: xlsx\ndescription: 改過\n---\nbody2";
    let r = c
        .send(
            Method::PUT,
            &format!("/api/skills/pending/{id}/md"),
            Some(json!({ "text": md })),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["description"], "改過");
    assert_ne!(r.json["id"], card["id"]);
    assert_eq!(
        c.get(&format!("/api/skills/pending/{id}")).await.status,
        StatusCode::NOT_FOUND
    );
    let bad = c
        .send(
            Method::PUT,
            &format!("/api/skills/pending/{}/md", r.json["id"]),
            Some(json!({ "text": "x" })),
            &[],
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}
