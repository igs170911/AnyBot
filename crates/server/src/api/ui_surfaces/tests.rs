//! End-to-end HTTP tests for native UI surfaces persistence, projection, fallback,
//! and action authorization (M4 U-4, U-5, U-6, INV-ui-4).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::test_support::Client;

async fn setup_thread(name: &str) -> (Client, i64) {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let bot = c.post("/api/bots", json!({"name": "UI Bot"})).await.json["id"]
        .as_i64()
        .unwrap();
    let thread = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    (c, thread)
}

fn sample_surface(revision: u32) -> Value {
    json!({
        "schema_version": 1,
        "surface_id": "loan-calc-1",
        "revision": revision,
        "title": "Loan Comparison",
        "fallback_text": "Monthly payment table",
        "root": "root",
        "nodes": [
            {
                "id": "root",
                "type": "card",
                "children": ["calc"],
                "props": { "title": "Loan Comparison" }
            },
            {
                "id": "calc",
                "type": "calculator",
                "children": [],
                "props": { "formula": "loan_payment" }
            }
        ],
        "data": {},
        "source_refs": [
            { "event_seq": null, "origin": "user_provided", "label": "Loan terms" }
        ],
        "actions": [
            { "id": "save_inputs", "kind": "persist_state", "label": "Save inputs" },
            { "id": "apply_loan", "kind": "external_effect", "label": "Submit" }
        ]
    })
}

// INV-ui-4
#[tokio::test]
async fn valid_surface_persists_projects_and_records_rendered_event() {
    let (mut c, thread) = setup_thread("ui-surf-ok").await;
    let url = format!("/api/threads/{thread}/surfaces");
    let res = c.post(&url, sample_surface(1)).await;
    assert_eq!(res.status, StatusCode::CREATED);

    let listed = c.get(&url).await;
    assert_eq!(listed.status, StatusCode::OK);
    let surfaces = listed.json["surfaces"].as_array().unwrap().clone();
    assert_eq!(surfaces.len(), 1);
    assert_eq!(surfaces[0]["surface"]["surface_id"], "loan-calc-1");
    assert_eq!(surfaces[0]["surface"]["revision"], 1);

    // Same revision update is rejected with 409
    let clash = c.post(&url, sample_surface(1)).await;
    assert_eq!(clash.status, StatusCode::CONFLICT);

    // Higher revision updates cleanly
    let upd = c.post(&url, sample_surface(2)).await;
    assert_eq!(upd.status, StatusCode::CREATED);
    let listed2 = c.get(&url).await;
    assert_eq!(listed2.json["surfaces"][0]["surface"]["revision"], 2);

    // Verify presentation.rendered was emitted in thread events
    let events = c.db.thread_history(thread).await.unwrap();
    assert!(
        events
            .iter()
            .any(|e| e.data.kind == "presentation.rendered")
    );
}

// INV-ui-4
#[tokio::test]
async fn invalid_surface_returns_400_and_emits_presentation_fallback() {
    let (mut c, thread) = setup_thread("ui-surf-bad").await;
    let url = format!("/api/threads/{thread}/surfaces");
    let mut bad = sample_surface(1);
    bad["nodes"][1]["props"]["href"] = json!("javascript:alert(1)");
    let res = c.post(&url, bad).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    let listed = c.get(&url).await;
    assert_eq!(listed.json["surfaces"].as_array().unwrap().len(), 0);

    let events = c.db.thread_history(thread).await.unwrap();
    assert!(
        events
            .iter()
            .any(|e| e.data.kind == "presentation.fallback")
    );
}

// INV-ui-4
#[tokio::test]
async fn actions_reject_stale_revision_and_unconfirmed_external_effect() {
    let (mut c, thread) = setup_thread("ui-surf-act").await;
    let url = format!("/api/threads/{thread}/surfaces");
    assert_eq!(
        c.post(&url, sample_surface(1)).await.status,
        StatusCode::CREATED
    );
    assert_eq!(
        c.post(&url, sample_surface(2)).await.status,
        StatusCode::CREATED
    );

    let act_url = format!("/api/threads/{thread}/surfaces/loan-calc-1/actions");
    // Stale revision 1 rejected
    let stale = c
        .post(
            &act_url,
            json!({"action_id": "save_inputs", "revision": 1, "payload": {"rate": 2.1}}),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);

    // Current revision persist_state succeeds and is reflected in GET projection
    let ok = c
        .post(
            &act_url,
            json!({"action_id": "save_inputs", "revision": 2, "payload": {"rate": 2.1}}),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    let listed = c.get(&url).await;
    assert_eq!(listed.json["surfaces"][0]["state"]["rate"], 2.1);

    // Unconfirmed external_effect rejected with 403
    let denied = c
        .post(
            &act_url,
            json!({"action_id": "apply_loan", "revision": 2, "confirmed": false}),
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);

    // Confirmed external_effect succeeds
    let confirmed = c
        .post(
            &act_url,
            json!({"action_id": "apply_loan", "revision": 2, "confirmed": true}),
        )
        .await;
    assert_eq!(confirmed.status, StatusCode::OK);
}
