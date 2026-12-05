//! Tests of the update card's API against a local fake release server.

use std::path::{Path, PathBuf};

use anybot_store::Target;
use anybot_update::test_support::FakeServer;
use axum::http::StatusCode;
use serde_json::json;

use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

async fn signed_in(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

async fn set_source(state: &AppState, url: &str) {
    state
        .db()
        .set_setting("update.source", Target::System, json!(url), "test")
        .await
        .unwrap();
}

/// A program that says `version` when asked, as a downloaded release would.
fn program(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\n[ \"$1\" = __anybot_version ] && echo {version}\n").into_bytes()
}

fn here() -> (&'static str, &'static str) {
    anybot_update::platform()
}

/// The running program, as a file the test may replace.
fn fake_exe(state: &AppState) -> PathBuf {
    let dir = state.db().data_dir().join("bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("anybot");
    std::fs::write(&exe, "old program").unwrap();
    state.run().set_exe(exe.clone());
    exe
}

async fn kinds(state: &AppState) -> Vec<String> {
    let all = state.db().read_since(0, 1000).await.unwrap();
    all.into_iter().map(|e| e.data.kind).collect()
}

// NFR-sys-17
#[tokio::test]
async fn with_no_source_nothing_is_asked_and_the_card_says_so() {
    let (mut c, state) = signed_in("update-nosource").await;
    let r = c.get("/api/system/update").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["current"], env!("CARGO_PKG_VERSION"));
    assert_eq!(r.json["source_set"], false);
    assert_eq!(r.json["available"], false);
    assert_eq!(r.json["auto_check"], true);
    let r = c.post("/api/system/update/check", json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "update_no_source");
    assert!(!kinds(&state).await.contains(&"update.checked".to_owned()));
}

// FR-set-26
#[tokio::test]
async fn a_check_finds_the_newer_version_and_what_changed() {
    let (mut c, state) = signed_in("update-check").await;
    let srv = FakeServer::start().await.unwrap();
    srv.publish("9.9.9", &[(here().0, here().1, &program("9.9.9"))]);
    set_source(&state, &srv.base).await;
    let r = c.post("/api/system/update/check", json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["available"], true);
    assert_eq!(r.json["checked"]["latest"], "9.9.9");
    assert_eq!(r.json["checked"]["notes"]["zh-TW"], "- test release");
    assert_eq!(r.json["checked"]["auto"], false);
    // the same version as this one is not newer
    srv.publish(env!("CARGO_PKG_VERSION"), &[]);
    let r = c.post("/api/system/update/check", json!({})).await;
    assert_eq!(r.json["available"], false);
}

// FR-set-26
#[tokio::test]
async fn a_list_not_signed_by_anybot_is_refused_and_written_down() {
    let (mut c, state) = signed_in("update-badsig").await;
    let srv = FakeServer::start().await.unwrap();
    srv.publish("9.9.9", &[]);
    srv.put("/latest.json.sig", "00".repeat(64));
    set_source(&state, &srv.base).await;
    let r = c.post("/api/system/update/check", json!({})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "update_bad_signature");
    let r = c.get("/api/system/update").await;
    assert_eq!(r.json["checked"]["error"], "update_bad_signature");
    assert_eq!(r.json["available"], false);
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

// FR-set-26
#[tokio::test]
async fn installing_backs_up_first_puts_the_new_program_in_place_and_restarts() {
    let (mut c, state) = signed_in("update-install").await;
    let exe = fake_exe(&state);
    let srv = FakeServer::start().await.unwrap();
    let new = program("9.9.9");
    srv.publish("9.9.9", &[(here().0, here().1, &new)]);
    set_source(&state, &srv.base).await;
    let r = c.post("/api/system/update/install", json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["to"], "9.9.9");
    assert!(state.run().restart_wanted());
    assert_eq!(std::fs::read(&exe).unwrap(), new);
    let updates = state.db().data_dir().join("updates");
    assert_eq!(read(&updates.join("before/anybot")), "old program");
    let pending = anybot_update::read_pending(&updates).unwrap();
    assert_eq!(pending.to, "9.9.9");
    assert!(Path::new(&pending.backup.unwrap()).is_file());
    assert!(kinds(&state).await.contains(&"backup.done".to_owned()));
    // the list stays beside the program, for the hands
    assert!(updates.join("9.9.9/latest.json.sig").is_file());
}

// FR-set-26
#[tokio::test]
async fn nothing_changes_when_there_is_no_newer_version_or_it_does_not_start() {
    let (mut c, state) = signed_in("update-refused").await;
    let exe = fake_exe(&state);
    let srv = FakeServer::start().await.unwrap();
    set_source(&state, &srv.base).await;
    srv.publish(env!("CARGO_PKG_VERSION"), &[(here().0, here().1, b"x")]);
    let r = c.post("/api/system/update/install", json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "update_none");
    // a program that says another version is never put in place, and no backup is made for it
    srv.publish("9.9.9", &[(here().0, here().1, &program("1.0.0"))]);
    let r = c.post("/api/system/update/install", json!({})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "update_wont_run");
    assert_eq!(read(&exe), "old program");
    assert!(!state.run().restart_wanted());
    assert!(!kinds(&state).await.contains(&"backup.done".to_owned()));
    // no program for this computer
    srv.publish("9.9.9", &[("plan9", "mips", b"x")]);
    let r = c.post("/api/system/update/install", json!({})).await;
    assert_eq!(r.json["code"], "update_no_file");
    // signed out: refused
    let mut stranger = c.another();
    let r = stranger.post("/api/system/update/install", json!({})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn without_the_program_path_nothing_is_replaced() {
    let (mut c, state) = signed_in("update-noexe").await;
    let srv = FakeServer::start().await.unwrap();
    srv.publish("9.9.9", &[(here().0, here().1, &program("9.9.9"))]);
    set_source(&state, &srv.base).await;
    let r = c.post("/api/system/update/install", json!({})).await;
    assert_eq!(r.json["code"], "update_replace");
}
