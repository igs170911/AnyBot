//! The live view of the host's screen over a real WebSocket: state and pictures down, input up (FR-scr-14, FR-scr-15).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{Act, App, Backend, Error, Frame, NotReady, Shot, Status};
use anybot_tools::BoxFuture;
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
async fn the_state_comes_down_and_input_goes_up_only_once_the_screen_is_taken() {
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
    // the person's hand reaches the screen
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
    // no picture on this socket: the video is on its own line (`stream` or `video`)
    let more = tokio::time::timeout(Duration::from_millis(400), ws.next()).await;
    assert!(!matches!(more, Ok(Some(Ok(Message::Binary(_))))));
    ws.close(None).await.unwrap();
}

// FR-scr-14
#[tokio::test]
async fn a_page_webrtc_cannot_reach_takes_the_video_from_a_socket_and_leaving_stops_it() {
    let db = temp_db("video_socket");
    let fake = FakeScreen::demo();
    let state = AppState::new(db.clone(), vault_of(&db)).with_screen_backend(Arc::new(fake));
    let mut c = Client::with_state(db, state.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let (addr, cookie) = c.listen().await;
    let ask = || {
        format!("ws://{addr}/api/machines/1/screen/video")
            .into_client_request()
            .unwrap()
    };
    // the video needs the login too
    assert!(tokio_tungstenite::connect_async(ask()).await.is_err());
    let mut req = ask();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("connects");
    let Message::Binary(first) = next(&mut ws).await else {
        panic!("a picture comes");
    };
    assert_eq!(first.first(), Some(&1), "it starts from a key picture");
    assert!(first[1..].starts_with(&[0, 0, 0, 1]));
    assert_eq!(state.video().streams.viewers(1), 1);
    // it says it took it, and the next one comes
    ws.send(Message::text("")).await.unwrap();
    assert!(matches!(next(&mut ws).await, Message::Binary(_)));
    ws.close(None).await.unwrap();
    for _ in 0..100 {
        if state.video().streams.viewers(1) == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("nobody looks, and the screen is still being taken");
}

/// A desktop whose screen sleeps: it can be used, but gives no picture until it is woken.
struct Asleep(FakeScreen, Arc<AtomicUsize>);

impl Backend for Asleep {
    fn status(&self) -> BoxFuture<'_, Status> {
        self.0.status()
    }
    fn shot(&self) -> BoxFuture<'_, anybot_screen::Result<Shot>> {
        self.0.shot()
    }
    fn front(&self) -> BoxFuture<'_, anybot_screen::Result<App>> {
        self.0.front()
    }
    fn act(&self, act: Act) -> BoxFuture<'_, anybot_screen::Result<()>> {
        self.0.act(act)
    }
    fn live(&self) -> BoxFuture<'_, anybot_screen::Result<Frame>> {
        Box::pin(async { Err(Error::NotReady(NotReady::new("screen_asleep"))) })
    }
    fn wake(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

// INV-live-7
#[tokio::test]
async fn somebody_who_starts_looking_wakes_the_screen_and_a_line_made_again_does_not() {
    let db = temp_db("video_wakes");
    let woken = Arc::new(AtomicUsize::new(0));
    let screen = Asleep(FakeScreen::demo(), woken.clone());
    let state = AppState::new(db.clone(), vault_of(&db)).with_screen_backend(Arc::new(screen));
    let mut c = Client::with_state(db, state.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let (addr, cookie) = c.listen().await;
    let mut lines = Vec::new();
    for (query, times) in [("", 1), ("?again=true", 1), ("?again=false", 2)] {
        let mut req = format!("ws://{addr}/api/machines/1/screen/video{query}")
            .into_client_request()
            .unwrap();
        req.headers_mut().insert("cookie", cookie.parse().unwrap());
        let (ws, _) = tokio_tungstenite::connect_async(req)
            .await
            .expect("connects");
        lines.push(ws);
        assert_eq!(woken.load(Ordering::SeqCst), times, "{query}");
    }
    // the page is told why there is no picture
    for _ in 0..200 {
        if state.video().error(1).as_deref() == Some("screen_asleep") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("said {:?}", state.video().error(1));
}
