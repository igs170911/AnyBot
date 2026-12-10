//! Tests of `/api/import` over HTTP with an old-format folder (wiki 22).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_legacy::test_support::{CANARY, Shape, write_old_folder};
use anybot_store::{FileFilter, MemFilter, ViewCtx};
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::AppState;
use crate::test_support::{Client, temp_db, vault_of};

async fn rig(name: &str, shape: &Shape) -> (Client, AppState, PathBuf) {
    let db = temp_db(name);
    let old = db.data_dir().parent().unwrap().join(format!("{name}-old"));
    let _ = std::fs::remove_dir_all(&old);
    write_old_folder(&old, shape);
    anybot_store::scratch::track(&old);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({ "password": "longenough" }))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state, old)
}

/// Wait for the import to stop running; its final progress.
async fn settle(c: &mut Client) -> Value {
    for _ in 0..600 {
        let r = c.get("/api/import").await;
        let p = r.json["progress"].clone();
        if p["state"] != "running" {
            return r.json;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the import did not finish");
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p.clone());
                out.insert(p, Vec::new());
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn path_of(old: &Path) -> Value {
    json!({ "path": old.display().to_string() })
}

// FR-mig-4: the preview counts and writes nothing; NFR-mig-2: no key in it
#[tokio::test]
async fn preview_counts_and_writes_nothing() {
    let (mut c, state, old) = rig("import-preview", &Shape::default()).await;
    let r = c.post("/api/import/preview", path_of(&old)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(
        (r.json["bots"].as_i64(), r.json["keys"].as_i64()),
        (Some(3), Some(3))
    );
    assert_eq!(r.json["already"], json!({}));
    assert!(!r.text.contains(CANARY));
    assert!(state.db().list_bots(false).await.unwrap().is_empty());
    assert!(state.db().list_providers().await.unwrap().is_empty());
    let r = c
        .post("/api/import/preview", json!({ "path": "relative/dir" }))
        .await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("import_path_bad"))
    );
    let r = c
        .post(
            "/api/import/preview",
            json!({ "path": "/nonexistent/anybot-old" }),
        )
        .await;
    assert_eq!(r.json["code"], "import_no_state");
}

// FR-mig-5, 8, 9, 10; NFR-mig-1, 2, 4: a backup first, everything in the new model, the old folder untouched
#[tokio::test]
async fn import_brings_everything_and_leaves_the_old_folder_alone() {
    let (mut c, state, old) = rig("import-all", &Shape::default()).await;
    let before = snapshot(&old);
    let r = c.post("/api/import", path_of(&old)).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.text);
    let done = settle(&mut c).await;
    assert_eq!(done["progress"]["state"], "done", "{done}");
    assert_eq!(snapshot(&old), before);
    let db = state.db();
    // one backup before the import; the folder also holds the shared file pool (#687.1)
    assert_eq!(
        anybot_store::list_backups(&db.data_dir().join("backups")).len(),
        1
    );
    let report = &done["batches"][0]["report"];
    assert_eq!(report["counts"]["bots"], 3);
    assert_eq!(report["counts"]["keys"], 3);
    assert_eq!(report["counts"]["messages"], 58);
    assert_eq!(report["counts"]["memories"], 2);
    assert_eq!(report["counts"]["pages"], 5);
    assert_eq!(report["skills_pending"].as_array().unwrap().len(), 3);
    assert!(!done.to_string().contains(CANARY));
    let bots = db.list_bots(false).await.unwrap();
    let master = bots.iter().find(|b| b.name == "Master").unwrap();
    assert!(master.instructions.starts_with("Be calm.\n\nHelp Dan."));
    let ctx = ViewCtx {
        bot: Some(master.id),
        device: None,
    };
    let (mode, _) = db.get_setting("bot.permission_mode", ctx).await.unwrap();
    assert_eq!(mode, "rules");
    let models = db.get_bot_models(master.id).await.unwrap();
    assert_eq!(models.len(), 2);
    assert_eq!(
        (models[0].model.as_str(), models[0].thinking.as_str()),
        ("qwen3.8-flash-next", "deep")
    );
    let custom = db
        .get_provider(models[0].provider_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(custom.base_url, "http://10.0.0.9:8080/v1");
    let key = state
        .vault()
        .reveal_for_request(db, custom.key_secret_id.unwrap())
        .await
        .unwrap();
    assert_eq!(key.as_deref(), Some(CANARY));
    imported_content(&mut c, &state, master.id).await;
    mcp_servers_came_in(&state).await;
}

/// The old connectors are MCP servers now, linked to no Bot, their secrets kept as references.
async fn mcp_servers_came_in(state: &AppState) {
    let servers = state.db().list_mcp_servers().await.unwrap();
    let names: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["fetch", "thinking", "playwright", "time"]);
    let fetch = &servers[0];
    assert_eq!(
        (fetch.transport.as_str(), fetch.command.as_str()),
        ("stdio", "uvx")
    );
    assert_eq!(fetch.args, ["mcp-server-fetch"]);
    let id = fetch.env["API_KEY"]["secret"].as_i64().unwrap();
    let value = state
        .vault()
        .reveal_for_request(state.db(), id)
        .await
        .unwrap();
    assert_eq!(value.as_deref(), Some("mcp-secret-1"));
    assert!(servers.iter().all(|s| s.enabled));
    assert!(state.db().mcp_links().await.unwrap().is_empty());
}

/// The conversation, notes and files of the import above.
async fn imported_content(c: &mut Client, state: &AppState, master: i64) {
    let db = state.db();
    let threads = db.bot_thread_ids(master).await.unwrap();
    assert_eq!(threads.len(), 1);
    let r = c
        .get(&format!("/api/threads/{}/messages", threads[0]))
        .await;
    let items = r.json["items"].as_array().unwrap();
    let t0 = anybot_legacy::test_support::T0;
    assert!(!items.is_empty());
    for i in items {
        let at = i["at_ms"].as_i64().unwrap();
        assert!(
            (t0..t0 + 26 * 60_000).contains(&at),
            "kept its own time: {i}"
        );
    }
    assert!(items.iter().any(|i| {
        i["kind"] == "bot"
            && i["notes"][0]
                .as_str()
                .unwrap_or("")
                .contains("browser: open")
    }));
    let notes = db.memory_list(MemFilter::default()).await.unwrap();
    assert_eq!(notes.len(), 2);
    let files = db.list_files(FileFilter::default(), 50).await.unwrap();
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    assert!(
        names.contains(&"mcp-servers.json")
            && names.contains(&"import-report.md")
            && names.contains(&"Page 5.md")
    );
    let mcp = std::fs::read_to_string(
        db.file_path(files.iter().find(|f| f.name == "mcp-servers.json").unwrap()),
    )
    .unwrap();
    assert!(!mcp.contains("mcp-secret-1") && mcp.contains("MCP fetch env.API_KEY"));
    for f in &files {
        assert!(
            !std::fs::read_to_string(db.file_path(f))
                .unwrap_or_default()
                .contains(CANARY)
        );
    }
}

// FR-mig-6, 7: the same folder again brings nothing new; taking it back removes what it made
#[tokio::test]
async fn again_skips_and_undo_takes_it_all_back() {
    let (mut c, state, old) = rig("import-again", &Shape::default()).await;
    c.post("/api/import", path_of(&old)).await;
    let first = settle(&mut c).await;
    let batch = first["batches"][0]["id"].as_i64().unwrap();
    let r = c.post("/api/import/preview", path_of(&old)).await;
    assert_eq!(r.json["already"]["bot"], 3);
    c.post("/api/import", path_of(&old)).await;
    let second = settle(&mut c).await;
    assert_eq!(second["progress"]["state"], "done");
    assert_eq!(second["batches"][0]["report"]["counts"].get("bots"), None);
    assert_eq!(second["batches"][0]["report"]["already"]["bots"], 3);
    assert_eq!(state.db().list_bots(false).await.unwrap().len(), 3);
    let r = c
        .post(&format!("/api/import/{batch}/undo"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert!(r.json["removed"].as_i64().unwrap() > 10);
    assert!(state.db().list_bots(false).await.unwrap().is_empty());
    assert!(state.db().list_providers().await.unwrap().is_empty());
    assert!(state.db().list_mcp_servers().await.unwrap().is_empty());
    let pages = state
        .db()
        .list_files(FileFilter::default(), 50)
        .await
        .unwrap();
    assert_eq!(pages.len(), 1, "only the second import's report stays");
    let r = c
        .post(&format!("/api/import/{batch}/undo"), json!({}))
        .await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::CONFLICT, Some("import_not_done"))
    );
    let r = c.post("/api/import", path_of(&old)).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    let third = settle(&mut c).await;
    assert_eq!(
        third["batches"][0]["report"]["counts"]["bots"], 3,
        "after the undo it comes in again"
    );
}

// FR-mig-3, FR-mig-8: without the old key the services come without keys and the report says which to type again
#[tokio::test]
async fn without_the_key_the_report_lists_keys_to_type_again() {
    let (mut c, state, old) = rig(
        "import-nokey",
        &Shape {
            key_file: false,
            ..Shape::default()
        },
    )
    .await;
    c.post("/api/import", path_of(&old)).await;
    let done = settle(&mut c).await;
    let report = &done["batches"][0]["report"];
    assert_eq!(
        report["keys_locked"],
        json!(["custom", "opencode-go", "xai"])
    );
    assert_eq!(report["counts"].get("keys"), None);
    for p in state.db().list_providers().await.unwrap() {
        assert!(p.key_secret_id.is_none());
    }
}

// FR-mig-5: something failing halfway takes back what was already made
#[tokio::test]
async fn a_failure_halfway_takes_everything_back() {
    let (mut c, state, old) = rig("import-fail", &Shape::default()).await;
    // the first file the import writes cannot be written
    let blocked = state.db().data_dir().join("tmp/import/out-1-0");
    std::fs::create_dir_all(&blocked).unwrap();
    c.post("/api/import", path_of(&old)).await;
    let done = settle(&mut c).await;
    assert_eq!(done["progress"]["state"], "failed");
    assert_eq!(done["batches"][0]["state"], "failed");
    assert!(state.db().list_bots(false).await.unwrap().is_empty());
    assert!(state.db().list_providers().await.unwrap().is_empty());
}

// FR-mig-3: a vault item comes in as a secret (the value not in the report), again skips it, undo removes it
#[tokio::test]
async fn a_vault_login_comes_in_once_and_goes_with_the_undo() {
    let (mut c, state, old) = rig(
        "import-vault",
        &Shape {
            vault: true,
            ..Shape::default()
        },
    )
    .await;
    let r = c.post("/api/import/preview", path_of(&old)).await;
    assert_eq!(r.json["vault"], 1, "{}", r.text);
    c.post("/api/import", path_of(&old)).await;
    let first = settle(&mut c).await;
    assert_eq!(first["progress"]["state"], "done", "{first}");
    assert_eq!(first["batches"][0]["report"]["counts"]["secrets"], 1);
    assert!(!first.to_string().contains("pw-vault"));
    let before = state.vault().list_secrets(state.db()).await.unwrap().len();
    assert!(before >= 1);
    c.post("/api/import", path_of(&old)).await;
    let second = settle(&mut c).await;
    assert_eq!(second["batches"][0]["report"]["already"]["secrets"], 1);
    assert_eq!(
        state.vault().list_secrets(state.db()).await.unwrap().len(),
        before
    );
    let batch = first["batches"][0]["id"].as_i64().unwrap();
    let r = c
        .post(&format!("/api/import/{batch}/undo"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let left = state.vault().list_secrets(state.db()).await.unwrap().len();
    assert_eq!(left, 0, "the login and the keys it brought are gone");
}
