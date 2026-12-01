//! A tiny HTTP server for tests: replays scripted replies, one per request.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// What the server does with one request.
#[derive(Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    /// Pieces of the body, each written after its delay.
    pub pieces: Vec<(Duration, Vec<u8>)>,
    /// Keep the connection open and silent after the last piece.
    pub stall: bool,
}

impl Reply {
    pub fn ok(content_type: &'static str, body: &[u8]) -> Self {
        Self {
            status: 200,
            headers: vec![("Content-Type", content_type.to_owned())],
            pieces: vec![(Duration::ZERO, body.to_vec())],
            stall: false,
        }
    }

    /// Body cut into pieces of `size` bytes, to prove framing survives.
    pub fn sse_in_pieces(body: &[u8], size: usize) -> Self {
        let mut r = Self::ok("text/event-stream", b"");
        r.pieces = body
            .chunks(size)
            .map(|c| (Duration::ZERO, c.to_vec()))
            .collect();
        r
    }

    pub fn status(code: u16, body: &str) -> Self {
        let mut r = Self::ok("application/json", body.as_bytes());
        r.status = code;
        r
    }
}

pub struct Fake {
    pub base: String,
    pub hits: Arc<AtomicUsize>,
    pub requests: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    /// Reply `i` answers request `i`; the last one repeats.
    pub async fn start(replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (h, r) = (hits.clone(), requests.clone());
        tokio::spawn(async move {
            while let Ok((sock, _)) = listener.accept().await {
                let n = h.fetch_add(1, Ordering::SeqCst);
                let reply = replies[n.min(replies.len() - 1)].clone();
                tokio::spawn(serve(sock, reply, r.clone()));
            }
        });
        Self {
            base,
            hits,
            requests,
        }
    }

    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

async fn read_request(sock: &mut TcpStream) -> String {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        let n = sock.read(&mut tmp).await.unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        let text = String::from_utf8_lossy(&buf).into_owned();
        if let Some(i) = text.find("\r\n\r\n") {
            let len = text[..i]
                .to_lowercase()
                .lines()
                .find_map(|l| {
                    l.strip_prefix("content-length:")
                        .map(str::trim)
                        .map(str::to_owned)
                })
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            if buf.len() >= i + 4 + len {
                break;
            }
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

async fn serve(mut sock: TcpStream, reply: Reply, log: Arc<Mutex<Vec<String>>>) {
    let req = read_request(&mut sock).await;
    if let Ok(mut l) = log.lock() {
        l.push(req);
    }
    let mut head = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", reply.status);
    for (k, v) in &reply.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = sock.write_all(head.as_bytes()).await;
    for (delay, bytes) in &reply.pieces {
        tokio::time::sleep(*delay).await;
        let _ = sock.write_all(bytes).await;
        let _ = sock.flush().await;
    }
    if reply.stall {
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
