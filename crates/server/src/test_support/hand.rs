//! A hand played by a test: it speaks the machines' protocol over a line that never leaves this program.

use std::time::Duration;

use anybot_machine::{Caps, Identity, Link, Msg};
use futures_util::StreamExt;
use serde_json::Value;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use crate::AppState;
use crate::test_support::Client;

/// The longest a test waits for one thing.
const WAIT: Duration = Duration::from_secs(5);

/// A machine that can do everything and has a screen.
pub fn caps() -> Caps {
    Caps::here(true, true, true)
}

/// A paired machine called `studio`: its id.
pub async fn paired(state: &AppState, caps: &Caps) -> i64 {
    let caps = serde_json::to_string(caps).unwrap();
    let (key, os) = (anybot_store::hash_text("k"), "f".to_owned());
    let machines = state.db();
    let added = machines.add_machine("studio".into(), key, os, caps, "1".into());
    added.await.unwrap()
}

pub struct FakeHand(pub Link);

impl FakeHand {
    /// The machine `id` connects.
    pub async fn connect(state: &AppState, id: i64, caps: Caps) -> Self {
        let (host, hand) = Link::pair();
        let hub = state.hub().clone();
        let ident = Identity {
            root_pem: "root".into(),
            name: "main".into(),
        };
        tokio::spawn(async move { hub.serve(host, ident).await });
        let mut hand = Self(hand);
        let key = "k".to_owned();
        assert!(hand.0.send(&Msg::Hello { key, caps }).await);
        assert!(matches!(hand.heard().await, Msg::Ready { .. }));
        for _ in 0..200 {
            if state.hub().is_online(id) {
                return hand;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("the hand never came online");
    }

    /// The next message that is not a beat or the list of Bots.
    pub async fn heard(&mut self) -> Msg {
        loop {
            let text = tokio::time::timeout(WAIT, self.0.rx.recv()).await;
            match Msg::parse(&text.unwrap().unwrap()).unwrap() {
                Msg::Beat | Msg::Bots { .. } | Msg::TurnEnded { .. } => {}
                m => return m,
            }
        }
    }

    /// Wait until the host starts (`true`) or stops watching the screen, or the tab of a conversation.
    pub async fn watched(&mut self, want: bool, of: Option<i64>) {
        loop {
            if let Msg::Watch { on, thread } = self.heard().await
                && on == want
                && thread == of
            {
                return;
            }
        }
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// A page's WebSocket to `path` on the server of `c`.
pub async fn page(c: &Client, path: &str) -> Socket {
    let (addr, cookie) = c.listen().await;
    let mut req = format!("ws://{addr}{path}").into_client_request().unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    tokio_tungstenite::connect_async(req).await.unwrap().0
}

/// Read `ws` until a message `want` takes something from.
pub async fn until<T>(ws: &mut Socket, want: impl Fn(&Message) -> Option<T>) -> T {
    let found = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(got) = want(&ws.next().await.unwrap().unwrap()) {
                return got;
            }
        }
    });
    found.await.unwrap()
}

/// The JSON of a text message.
pub fn json_of(m: &Message) -> Option<Value> {
    match m {
        Message::Text(t) => serde_json::from_str(t.as_str()).ok(),
        _ => None,
    }
}
