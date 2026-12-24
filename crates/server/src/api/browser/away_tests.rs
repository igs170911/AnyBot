//! A Bot's tab on a hand, seen and driven from a page of the host (FR-br-13, FR-br-14, FR-mach-8).

use anybot_machine::{LIVE_BROWSER, LIVE_STREAM, Msg};
use axum::http::Method;
use futures_util::SinkExt;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use crate::AppState;
use crate::test_support::hand::{FakeHand, caps, json_of, page, paired, until};
use crate::test_support::{Client, temp_db, vault_of};

async fn say(hand: &FakeHand, thread: i64, event: &str, body: Value) {
    let msg = Msg::Stream {
        id: format!("{LIVE_STREAM}:{thread}"),
        kind: LIVE_BROWSER.to_owned(),
        data: json!({ "event": event, "body": body }).to_string(),
    };
    assert!(hand.0.send(&msg).await);
}

// FR-br-13, FR-br-14, INV-live-2
#[tokio::test]
async fn a_tab_on_a_hand_is_seen_and_driven_here_and_comes_back_with_the_hand() {
    let db = temp_db("tab-away");
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let id = paired(&state, &caps()).await;
    let mut hand = FakeHand::connect(&state, id, caps()).await;
    // the Bot opened a page on that machine
    let call = json!({ "id": "c", "name": "browser", "args": { "action": "open", "machine": anybot_store::machine_ref(id) } });
    let mut e = anybot_store::NewEvent::new("tool.call", "bot", call.to_string());
    e.thread_id = Some(7);
    state.db().append(e).await.unwrap();

    let mut ws = page(&c, "/api/threads/7/browser/live").await;
    hand.watched(true, Some(7)).await;
    say(&hand, 7, "state", json!({ "live": true, "title": "shop" })).await;
    let seen = until(&mut ws, json_of).await;
    assert_eq!(
        (&seen["title"], &seen["away"], &seen["taken"]),
        (&json!("shop"), &json!(true), &json!(false))
    );
    let picture = json!({ "data": "AAAA", "w": 8, "h": 6 });
    say(&hand, 7, "frame", picture).await;
    let size = until(&mut ws, |m| match m {
        Message::Binary(b) => Some(b[..4].to_vec()),
        _ => None,
    });
    assert_eq!(size.await, [0, 8, 0, 6]);

    // not theirs yet: what they do is refused, and the page is told
    let press = json!({ "type": "down", "x": 1, "y": 2 });
    ws.send(Message::text(press.to_string())).await.unwrap();
    let told = until(&mut ws, |m| json_of(m).filter(|v| v["notice"].is_string()));
    assert_eq!(told.await["code"], "browser_not_taken");
    let taken = c
        .send(
            Method::PUT,
            "/api/threads/7/browser/taken",
            Some(json!({"taken": true})),
            &[],
        )
        .await;
    assert!(taken.status.is_success(), "{}", taken.text);
    ws.send(Message::text(press.to_string())).await.unwrap();
    let Msg::Input { input, thread } = hand.heard().await else {
        panic!("the press reaches the hand");
    };
    assert_eq!((input["x"].as_i64(), thread), (Some(1), Some(7)));

    // the hand drops off and comes back: the page goes on without being opened again
    drop(hand);
    let mut hand = FakeHand::connect(&state, id, caps()).await;
    hand.watched(true, Some(7)).await;
    say(&hand, 7, "state", json!({ "live": true, "title": "back" })).await;
    until(&mut ws, |m| json_of(m).filter(|v| v["title"] == "back")).await;
    ws.close(None).await.unwrap();
    hand.watched(false, Some(7)).await;
}
