//! Tests of the event stream API.

use std::time::Duration;

use anybot_store::NewEvent;
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};

use crate::test_support::Client;

/// One parsed SSE message.
struct Msg {
    id: u64,
    data: Value,
}

/// Reads SSE messages from a response body.
struct Sse {
    body: Body,
    buf: String,
}

impl Sse {
    fn new(body: Body) -> Self {
        Self {
            body,
            buf: String::new(),
        }
    }

    async fn next(&mut self) -> Msg {
        loop {
            if let Some(end) = self.buf.find("\n\n") {
                let frame: String = self.buf.drain(..end + 2).collect();
                if let Some(m) = parse(&frame) {
                    return m;
                }
                continue;
            }
            let frame = tokio::time::timeout(Duration::from_secs(10), self.body.frame())
                .await
                .expect("timed out waiting for an event")
                .expect("stream ended")
                .unwrap();
            if let Some(data) = frame.data_ref() {
                self.buf.push_str(&String::from_utf8_lossy(data));
            }
        }
    }

    async fn take(&mut self, n: usize) -> Vec<Msg> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.push(self.next().await);
        }
        out
    }

    /// True if nothing arrives for a moment.
    async fn quiet(&mut self) -> bool {
        tokio::time::timeout(Duration::from_millis(200), self.next())
            .await
            .is_err()
    }
}

fn parse(frame: &str) -> Option<Msg> {
    let field = |name: &str| {
        frame
            .lines()
            .find_map(|l| l.strip_prefix(name).map(|v| v.trim().to_owned()))
    };
    Some(Msg {
        id: field("id:")?.parse().ok()?,
        data: serde_json::from_str(&field("data:")?).ok()?,
    })
}

async fn login() -> Client {
    let mut c = Client::fresh("events");
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn post(c: &mut Client, id: &str, text: &str) -> u64 {
    let r = c
        .post("/api/test-event", json!({"client_id": id, "text": text}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    r.json["seq"].as_u64().unwrap()
}

#[tokio::test]
async fn reconnect_resends_missed() {
    let mut c = login().await; // seq 1 = auth.setup
    let a = post(&mut c, "a", "one").await;
    let res = c.open("/api/events", &[]).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CONTENT_TYPE], "text/event-stream");
    let mut sse = Sse::new(res.into_body());
    let first = sse.take(2).await;
    assert_eq!(first[0].data["kind"], "auth.setup");
    assert_eq!(
        (first[1].id, first[1].data["kind"].as_str()),
        (a, Some("test"))
    );
    assert_eq!(first[1].data["body"], json!({"text": "one"}));
    assert_eq!(first[1].data["actor"], "you");

    // live event while connected
    let b = post(&mut c, "b", "two").await;
    assert_eq!(sse.next().await.id, b);
    drop(sse);

    // events appended while disconnected come back, once each
    let c2 = post(&mut c, "c", "three").await;
    let d = post(&mut c, "d", "four").await;
    let res = c
        .open("/api/events", &[("last-event-id", &b.to_string())])
        .await;
    let mut sse = Sse::new(res.into_body());
    let ids: Vec<u64> = sse.take(2).await.iter().map(|m| m.id).collect();
    assert_eq!(ids, [c2, d]);
    assert!(sse.quiet().await);

    // ?since= works too, and the header wins over it
    let res = c.open(&format!("/api/events?since={c2}"), &[]).await;
    assert_eq!(Sse::new(res.into_body()).next().await.id, d);
    let res = c
        .open("/api/events?since=0", &[("last-event-id", &c2.to_string())])
        .await;
    assert_eq!(Sse::new(res.into_body()).next().await.id, d);
}

// FR-chat-11
#[tokio::test]
async fn duplicate_client_id_is_ignored() {
    let mut c = login().await;
    let first = post(&mut c, "same", "x").await;
    let again = post(&mut c, "same", "y").await;
    assert_eq!(first, again);
    let tests: Vec<_> =
        c.db.read_since(0, 100)
            .await
            .unwrap()
            .into_iter()
            .filter(|e| e.data.kind == "test")
            .collect();
    assert_eq!(tests.len(), 1);
    assert_eq!(tests[0].data.body, json!({"text": "x"}).to_string());
    let r = c
        .post("/api/test-event", json!({"client_id": " ", "text": "x"}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn lagging_reader_loses_nothing() {
    let c = login().await;
    let res = c.open("/api/events", &[]).await;
    let mut sse = Sse::new(res.into_body());
    let first = sse.next().await.id;
    // Far more events than the broadcast channel holds, while nobody reads.
    for i in 0..1500 {
        let mut e = NewEvent::new("test", "you", json!({"text": i.to_string()}).to_string());
        e.client_id = Some(format!("n{i}"));
        c.db.append(e).await.unwrap();
    }
    let got = sse.take(1500).await;
    let ids: Vec<u64> = got.iter().map(|m| m.id).collect();
    let want: Vec<u64> = (first + 1..first + 1501).collect();
    assert_eq!(ids, want);
    assert!(sse.quiet().await);
}

#[tokio::test]
async fn events_need_login() {
    let mut c = Client::fresh("events-401");
    assert_eq!(c.get("/api/events").await.status, StatusCode::UNAUTHORIZED);
    let r = c
        .send(
            Method::POST,
            "/api/test-event",
            Some(json!({"client_id": "a", "text": "x"})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn revoked_device_sse_closes() {
    let mut x = login().await;
    let mut y = x.another();
    let r = y
        .post(
            "/api/auth/login",
            json!({"password": "longenough", "device_name": "y"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let x_id = x.get("/api/devices").await.json["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["current"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let mut body = x.open("/api/events", &[]).await.into_body();
    // wait until the stream is live
    let _ = tokio::time::timeout(Duration::from_millis(200), body.frame()).await;

    let r = y
        .send(Method::DELETE, &format!("/api/devices/{x_id}"), None, &[])
        .await;
    assert_eq!(r.status, StatusCode::OK);

    let ended = tokio::time::timeout(Duration::from_secs(1), async {
        while body.frame().await.is_some() {}
    })
    .await;
    assert!(ended.is_ok(), "stream still open after revoke");
}

#[tokio::test]
async fn tail_then_since_sends_only_new_events() {
    let mut c = login().await;
    post(&mut c, "a", "old").await;
    let r = c.get("/api/events/tail").await;
    assert_eq!(r.status, StatusCode::OK);
    let tail = r.json["seq"].as_u64().unwrap();
    assert_eq!(tail, post(&mut c, "b", "x").await - 1);
    let res = c.open(&format!("/api/events?since={tail}"), &[]).await;
    let mut sse = Sse::new(res.into_body());
    assert_eq!(sse.next().await.data["body"], json!({"text": "x"}));
    assert!(sse.quiet().await);
    let live = post(&mut c, "c", "new").await;
    assert_eq!(sse.next().await.id, live);
}
