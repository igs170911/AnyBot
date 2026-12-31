//! Tests of one skill of the library: edit, versions, diff, restore, delete, zip, trust for everyone.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::tests::add;
use crate::test_support::Client;

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn put(c: &mut Client, path: &str, body: serde_json::Value) -> crate::test_support::Reply {
    c.send(Method::PUT, path, Some(body), &[]).await
}

// FR-skill-4, FR-skill-22
#[tokio::test]
async fn an_edit_is_a_version_the_diff_shows_it_and_restore_goes_back() {
    let mut c = login("skill_library_edit").await;
    let id = add(&c, "xlsx", "").await;
    let md = "---\nname: xlsx\ndescription: new line\n---\n內容改了";
    let r = put(&mut c, &format!("/api/skills/{id}/md"), json!({"text": md})).await;
    assert_eq!(
        (r.status, r.json["version"].as_i64()),
        (StatusCode::OK, Some(2))
    );
    let d = c.get(&format!("/api/skills/{id}")).await;
    assert_eq!(d.json["skill"]["version"], 2);
    assert_eq!(d.json["versions"].as_array().unwrap().len(), 2);
    assert_eq!(d.json["skill"]["description"], "new line");
    let diff = c.get(&format!("/api/skills/{id}/diff?from=1&to=2")).await;
    assert_eq!(diff.json["changes"][0]["path"], "SKILL.md");
    assert_eq!(diff.json["changes"][0]["kind"], "changed");
    let back = c
        .post(&format!("/api/skills/{id}/restore"), json!({"version": 1}))
        .await;
    assert_eq!(back.json["version"], 3);
    let f = c.get(&format!("/api/skills/{id}/file?path=SKILL.md")).await;
    assert!(f.json["text"].as_str().unwrap().contains("內容"));
    assert!(!f.json["text"].as_str().unwrap().contains("改了"));
    let bad = put(
        &mut c,
        &format!("/api/skills/{id}/md"),
        json!({"text": "x"}),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(c.get("/api/skills/999").await.status, StatusCode::NOT_FOUND);
}

// FR-skill-21
#[tokio::test]
async fn delete_goes_to_recently_deleted_and_comes_back() {
    let mut c = login("skill_library_delete").await;
    let id = add(&c, "pdf", "").await;
    let r = c
        .send(Method::DELETE, &format!("/api/skills/{id}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(
        c.get("/api/skills").await.json["skills"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let gone = c.get("/api/skills?deleted=true").await;
    assert_eq!(gone.json["skills"].as_array().unwrap().len(), 1);
    let r = c
        .post(&format!("/api/skills/{id}/undelete"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        c.get("/api/skills").await.json["skills"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

// FR-skill-21
#[tokio::test]
async fn the_zip_is_a_download() {
    let c = login("skill_library_zip").await;
    let id = add(&c, "pdf", "").await;
    let res = c.open(&format!("/api/skills/{id}/export"), &[]).await;
    assert_eq!(res.status(), StatusCode::OK);
    let disposition = res.headers()["content-disposition"]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(disposition.contains("pdf.zip"));
    let body = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    assert_eq!(&body[..2], b"PK");
}

// FR-skill-16
#[tokio::test]
async fn trust_without_a_bot_is_for_everyone_and_shows_in_the_page() {
    let mut c = login("skill_library_trust").await;
    let b = c.post("/api/bots", json!({"name": "甲"})).await.json["id"]
        .as_i64()
        .unwrap();
    let id = add(&c, "tool", "").await;
    c.db.skill_save(anybot_store::NewSkill {
        id: Some(id),
        name: "tool".into(),
        description: "d".into(),
        source: "manual".into(),
        builtin_key: None,
        note: String::new(),
        files: vec![
            anybot_store::SkillFile::new(
                "SKILL.md",
                b"---\nname: tool\ndescription: d\n---\nx".to_vec(),
            ),
            anybot_store::SkillFile::new("scripts/run.py", b"print(1)".to_vec()),
        ],
    })
    .await
    .unwrap();
    let before = c.get(&format!("/api/skills/{id}")).await;
    assert_eq!(before.json["trust"], json!({"total": 1, "trusted": 0}));
    let r = c.post(&format!("/api/skills/{id}/trust"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    let after = c.get(&format!("/api/skills/{id}")).await;
    assert_eq!(after.json["trust"], json!({"total": 1, "trusted": 1}));
    assert!(
        after.json["bots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == b)
    );
    let rules = c.db.gate_rules(b).await.unwrap();
    assert!(
        rules
            .iter()
            .any(|r| r.note == "skill-trust:tool" && r.target.ends_with("scripts/run.py"))
    );
    // deleting the skill takes its allow rules back everywhere; brought back, it must be trusted again (user 12-05)
    let r = c
        .send(Method::DELETE, &format!("/api/skills/{id}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let noted = |rules: Vec<anybot_store::GateRule>| {
        rules.iter().any(|r| r.note.starts_with("skill-trust:tool"))
    };
    assert!(!noted(c.db.gate_rules(b).await.unwrap()));
    assert!(!noted(c.db.gate_rules(0).await.unwrap()));
    c.post(&format!("/api/skills/{id}/undelete"), json!({}))
        .await;
    let back = c.get(&format!("/api/skills/{id}")).await;
    assert_eq!(back.json["trust"]["trusted"], 0);
}

// INV-evo-3
#[tokio::test]
async fn skill_list_and_detail_report_quality_stats_and_use_outcomes() {
    let mut c = login("skill_library_stats").await;
    let id = add(&c, "report", "").await;
    for turn in 1..=3 {
        c.db.skill_used_in_turn(id, 1, 99, Some(turn), Some(1))
            .await
            .unwrap();
        c.db.skill_settle_turn(99, turn, "failed").await.unwrap();
    }
    let list = c.get("/api/skills").await;
    let row = list.json["skills"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap();
    assert_eq!(row["stats"]["failed"], 3);
    assert_eq!(row["stats"]["fail_streak"], 3);
    assert_eq!(row["stats"]["needs_attention"], true);

    let detail = c.get(&format!("/api/skills/{id}")).await;
    assert_eq!(detail.json["skill"]["stats"]["needs_attention"], true);
    assert_eq!(detail.json["uses"][0]["outcome"], "failed");
    assert_eq!(detail.json["uses"][0]["version"], 1);
}

// INV-evo-4
#[tokio::test]
async fn bot_learned_skill_is_hidden_from_slash_by_default_and_toggles_via_api() {
    let mut c = login("skill_library_slash").await;
    let bot = c.post("/api/bots", json!({"name": "乙"})).await.json["id"]
        .as_i64()
        .unwrap();
    let (id, _) =
        c.db.skill_save(anybot_store::NewSkill {
            id: None,
            name: "auto-flow".into(),
            description: "bot learned".into(),
            source: "bot".into(),
            builtin_key: None,
            note: String::new(),
            files: vec![anybot_store::SkillFile::new(
                "SKILL.md",
                b"---\nname: auto-flow\ndescription: bot learned\n---\nx".to_vec(),
            )],
        })
        .await
        .unwrap();

    // Hidden from `/` menu by default, reported as slash_visible=false in detail & list
    let menu = c.get(&format!("/api/bots/{bot}/skills")).await;
    assert!(
        !menu.json["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == id)
    );
    let d = c.get(&format!("/api/skills/{id}")).await;
    assert_eq!(d.json["skill"]["slash_visible"], false);
    let list = c.get("/api/skills").await;
    let listed = list.json["skills"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap();
    assert_eq!(listed["slash_visible"], false);

    // Toggle on via PUT /api/skills/{id}/slash -> appears in `/` menu
    let on = put(
        &mut c,
        &format!("/api/skills/{id}/slash"),
        json!({ "visible": true }),
    )
    .await;
    assert_eq!(on.status, StatusCode::OK);
    assert_eq!(on.json["slash_visible"], true);
    let menu2 = c.get(&format!("/api/bots/{bot}/skills")).await;
    assert!(
        menu2.json["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == id)
    );

    // Toggle off again -> hidden from `/` menu
    let off = put(
        &mut c,
        &format!("/api/skills/{id}/slash"),
        json!({ "visible": false }),
    )
    .await;
    assert_eq!(off.status, StatusCode::OK);
    assert_eq!(off.json["slash_visible"], false);
    let menu3 = c.get(&format!("/api/bots/{bot}/skills")).await;
    assert!(
        !menu3.json["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == id)
    );
}
