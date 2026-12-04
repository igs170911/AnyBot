//! The live view of the host's screen over a real WebSocket: state and pictures down, input up (FR-scr-14, FR-scr-15).

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::Act;
use anybot_screen::test_support::FakeScreen;
use axum::http::Method;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn next(ws: &mut Socket) -> Message {
    tokio::time::timeout(Duration::from_secs(5), ws.next())
        .await
        .expect("a message in time")
        .expect("the socket is open")
        .expect("no error")
}

// FR-scr-14, FR-scr-15
#[tokio::test]
async fn the_state_and_a_jpeg_come_down_and_input_goes_up_only_once_the_screen_is_taken() {
    let db = temp_db("live_socket");
    let fake = FakeScreen::demo();
    let state =
        AppState::new(db.clone(), vault_of(&db)).with_screen_backend(Arc::new(fake.clone()));
    let mut c = Client::with_state(db, state);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert!(r.status.is_success());
    let (addr, cookie) = c.listen().await;
    // a socket needs the login like any other request
    let bare = format!("ws://{addr}/api/machines/1/screen/live")
        .into_client_request()
        .unwrap();
    assert!(tokio_tungstenite::connect_async(bare).await.is_err());
    let mut req = format!("ws://{addr}/api/machines/1/screen/live")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("connects");
    let Message::Text(text) = next(&mut ws).await else {
        panic!("the state comes first");
    };
    let seen: Value = serde_json::from_str(text.as_str()).unwrap();
    assert_eq!(
        (seen["screen"].as_bool(), seen["ready"].as_bool()),
        (Some(true), Some(true))
    );
    let Message::Binary(pic) = next(&mut ws).await else {
        panic!("then the picture");
    };
    // w, h, sw, sh, then a JPEG
    assert_eq!(&pic[..8], &[5, 0, 2, 208, 5, 0, 2, 208]);
    assert_eq!(&pic[8..10], &[0xff, 0xd8]);
    // input before taking the screen does nothing
    let at =
        json!({"x": 80, "y": 220, "w": 1280, "h": 720, "button": "left", "count": 1, "mods": []});
    let send = |kind: &str| {
        let mut v = at.clone();
        v["type"] = json!(kind);
        Message::text(v.to_string())
    };
    ws.send(send("down")).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(fake.acts().is_empty());
    let put = c
        .send(
            Method::PUT,
            "/api/machines/1/screen/taken",
            Some(json!({"taken": true})),
            &[],
        )
        .await;
    assert!(put.status.is_success());
    ws.send(send("down")).await.unwrap();
    ws.send(send("up")).await.unwrap();
    // the screen answers by changing, and the next picture comes at once
    let mut changed = false;
    for _ in 0..100 {
        if fake.acts().len() == 2 {
            changed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(changed, "{:?}", fake.acts());
    assert!(matches!(
        fake.acts().as_slice(),
        [
            Act::Press { down: true, .. },
            Act::Press { down: false, .. }
        ]
    ));
    let mut got_picture = false;
    for _ in 0..10 {
        if matches!(next(&mut ws).await, Message::Binary(_)) {
            got_picture = true;
            break;
        }
    }
    assert!(got_picture, "the clicked screen is sent");
    ws.close(None).await.unwrap();
}
