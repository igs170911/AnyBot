//! Tests of taking the screen of a machine.

use axum::http::{Method, StatusCode};
use axum::response::IntoResponse;
use serde_json::{Value, json};

use std::sync::Arc;

use anybot_screen::Act;
use anybot_screen::test_support::FakeScreen;

use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

async fn login(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

async fn put(c: &mut Client, id: i64, taken: bool) -> (StatusCode, Value) {
    let path = format!("/api/machines/{id}/screen/taken");
    let r = c
        .send(Method::PUT, &path, Some(json!({ "taken": taken })), &[])
        .await;
    (r.status, r.json)
}

// FR-scr-15
#[tokio::test]
async fn taking_and_giving_back_the_screen_is_remembered_and_written_as_events() {
    let (mut c, state) = login("screen_taken").await;
    assert_eq!(
        put(&mut c, 1, true).await,
        (StatusCode::OK, json!({"taken": true}))
    );
    // saying it twice writes one event
    put(&mut c, 1, true).await;
    assert!(state.screen_hold().is_taken(1));
    assert_eq!(put(&mut c, 1, false).await.1["taken"], json!(false));
    assert!(!state.screen_hold().is_taken(1));
    let events = state.db().read_since(0, 1000).await.unwrap_or_default();
    let kinds: Vec<&str> = events
        .iter()
        .map(|e| e.data.kind.as_str())
        .filter(|k| k.starts_with("live."))
        .collect();
    assert_eq!(kinds, ["live.taken", "live.given_back"]);
}

#[tokio::test]
async fn a_machine_that_is_not_there_has_no_screen_to_take() {
    let (mut c, _) = login("screen_taken_none").await;
    assert_eq!(put(&mut c, 99, true).await.0, StatusCode::NOT_FOUND);
}

async fn login_with_screen(name: &str) -> (Client, AppState, FakeScreen) {
    let db = temp_db(name);
    let fake = FakeScreen::demo();
    let state =
        AppState::new(db.clone(), vault_of(&db)).with_screen_backend(Arc::new(fake.clone()));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state, fake)
}

async fn send(state: &AppState, body: Value) -> Result<(), StatusCode> {
    super::apply_input(state, 1, None, body)
        .await
        .map_err(|e| e.into_response().status())
}

// FR-scr-15
#[tokio::test]
async fn input_needs_taken_and_lands_in_screen_pixels() {
    let (mut c, state, fake) = login_with_screen("screen_input").await;
    // the picture the page shows is half the size of the screen: (40, 110) there is (80, 220) here
    let at = json!({"x": 40, "y": 110, "w": 640, "h": 360});
    let press = |kind: &str, extra: Value| {
        let mut v = at.clone();
        v["type"] = json!(kind);
        v["button"] = json!("right");
        v["mods"] = extra;
        v
    };
    assert_eq!(
        send(&state, press("down", json!([]))).await,
        Err(StatusCode::CONFLICT)
    );
    assert!(fake.acts().is_empty());
    put(&mut c, 1, true).await;
    for body in [
        press("down", json!(["ctrl"])),
        json!({"type": "move", "x": 41, "y": 111, "w": 640, "h": 360}),
        press("up", json!(["ctrl"])),
        json!({"type": "key", "key": "c", "mods": ["ctrl"]}),
        json!({"type": "key", "key": "Enter", "mods": []}),
        json!({"type": "text", "text": "你好"}),
    ] {
        assert_eq!(send(&state, body).await, Ok(()));
    }
    let acts = fake.acts();
    let press = |down| Act::Press {
        at: (80, 220),
        right: true,
        down,
        mods: vec!["ctrl".to_owned()],
    };
    assert_eq!(
        acts,
        vec![
            press(true),
            Act::Move { at: (82, 222) },
            press(false),
            Act::Key {
                combo: "ctrl+c".into()
            },
            Act::Key {
                combo: "Enter".into()
            },
            Act::Type {
                text: "你好".into(),
                into: None,
                replace: false,
            },
        ]
    );
    // what the page cannot say is refused
    assert_eq!(
        send(&state, json!({"type": "dance"})).await,
        Err(StatusCode::BAD_REQUEST)
    );
}

// FR-scr-15
#[tokio::test]
async fn the_input_is_written_as_a_record_without_the_text_typed() {
    let (mut c, state, _fake) = login_with_screen("screen_input_record").await;
    put(&mut c, 1, true).await;
    assert_eq!(
        send(&state, json!({"type": "text", "text": "hunter2"})).await,
        Ok(())
    );
    // a pointer that only moved is not written down
    assert_eq!(
        send(
            &state,
            json!({"type": "move", "x": 1, "y": 1, "w": 10, "h": 10})
        )
        .await,
        Ok(())
    );
    let events = state.db().read_since(0, 1000).await.unwrap_or_default();
    let inputs: Vec<&str> = events
        .iter()
        .filter(|e| e.data.kind == "screen.input")
        .map(|e| e.data.body.as_str())
        .collect();
    assert_eq!(inputs.len(), 1);
    assert!(inputs[0].contains("text") && !inputs[0].contains("hunter2"));
}

/// What Chromium offers for a receive-only video, with a made-up certificate fingerprint.
const OFFER: &str = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0\r\n\
m=video 9 UDP/TLS/RTP/SAVPF 102\r\nc=IN IP4 0.0.0.0\r\na=rtcp:9 IN IP4 0.0.0.0\r\n\
a=ice-ufrag:abcd\r\na=ice-pwd:abcdefghijklmnopqrstuvwx\r\n\
a=fingerprint:sha-256 00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF\r\n\
a=setup:actpass\r\na=mid:0\r\na=recvonly\r\na=rtcp-mux\r\na=rtpmap:102 H264/90000\r\n\
a=rtcp-fb:102 nack\r\na=rtcp-fb:102 nack pli\r\n\
a=fmtp:102 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f\r\n";

// FR-scr-14
#[tokio::test]
async fn an_offer_for_the_hosts_screen_is_answered_and_a_bad_one_or_a_broken_screen_is_refused() {
    let db = temp_db("screen_stream_offer");
    let fake = FakeScreen::demo();
    let state =
        AppState::new(db.clone(), vault_of(&db)).with_screen_backend(Arc::new(fake.clone()));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let path = "/api/machines/1/screen/stream";
    let r = c.post(path, json!({"sdp": OFFER})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let answer = r.json["sdp"].as_str().unwrap_or_default();
    assert!(
        answer.contains("H264") && answer.contains("a=candidate"),
        "{answer}"
    );
    assert_eq!(state.video().streams.viewers(1), 1);
    let r = c.post(path, json!({"sdp": "nonsense"})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "screen_stream");
    fake.set_status(anybot_screen::Status::NotReady(
        anybot_screen::NotReady::new("permission"),
    ));
    let r = c.post(path, json!({"sdp": OFFER})).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "screen_none");
}
