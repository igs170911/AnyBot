//! The one WebSocket of a live view (a browser tab or a machine's screen): pictures and state go down,
//! the person's input goes up (FR-br-13, FR-scr-14, FR-scr-15).
//!
//! Down: a binary message is one JPEG behind an 8-byte header (`w`, `h`, `sw`, `sh`, each a big-endian
//! `u16`: the size input is given in, and the size of the screen it shows); a text message is the JSON of
//! the state. Up: a text message is one input of the person. A slow page is given the newest picture, never
//! a queue of old ones; every input asks the pump for a look at once.

use std::future::Future;
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket};
use base64::Engine;
use serde_json::Value;
use tokio::sync::{Notify, mpsc};

/// What the pump of a live view sends to the page.
#[derive(Debug, PartialEq)]
pub(crate) enum Down {
    /// What the picture is about (as JSON text).
    State(Value),
    /// One picture: the header and the JPEG.
    Frame(Vec<u8>),
}

fn side(n: u64) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

/// The picture `jpeg` as a message: `size` is `(w, h, sw, sh)`.
pub(crate) fn frame(jpeg: &[u8], size: (u32, u32, u32, u32)) -> Down {
    let mut out = Vec::with_capacity(8 + jpeg.len());
    for n in [size.0, size.1, size.2, size.3] {
        out.extend_from_slice(&side(u64::from(n)).to_be_bytes());
    }
    out.extend_from_slice(jpeg);
    Down::Frame(out)
}

/// A `frame` event body (`data` base64, `w`, `h`, and the screen's `sw`, `sh` when it has them) as a message.
pub(crate) fn frame_of(body: &Value) -> Option<Down> {
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(body.get("data")?.as_str()?)
        .ok()?;
    let n = |k: &str| body.get(k).and_then(Value::as_u64);
    let (w, h) = (n("w")?, n("h")?);
    let size = (w, h, n("sw").unwrap_or(w), n("sh").unwrap_or(h));
    let to = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
    Some(frame(
        &jpeg,
        (to(size.0), to(size.1), to(size.2), to(size.3)),
    ))
}

/// The event `name` with its `body` as a message (`state` or `frame`).
pub(crate) fn down_of(name: &str, body: &Value) -> Option<Down> {
    match name {
        "state" => Some(Down::State(body.clone())),
        "frame" => frame_of(body),
        _ => None,
    }
}

/// Everything waiting in `rx` behind `first`: the states in order, and only the newest picture.
fn newest(first: Down, rx: &mut mpsc::Receiver<Down>) -> Vec<Down> {
    let mut out = Vec::new();
    let mut picture = None;
    let mut next = Some(first);
    while let Some(d) = next {
        match d {
            Down::Frame(_) => picture = Some(d),
            Down::State(_) => out.push(d),
        }
        next = rx.try_recv().ok();
    }
    out.extend(picture);
    out
}

fn message(d: Down) -> Message {
    match d {
        Down::State(v) => Message::Text(v.to_string().into()),
        Down::Frame(b) => Message::Binary(b.into()),
    }
}

/// Hand what the person sent to `work`, one at a time, and ask the pump to look when each is done.
fn take_input<W, F>(
    work: W,
    poke: Arc<Notify>,
) -> (mpsc::Sender<Value>, tokio::task::JoinHandle<()>)
where
    W: Fn(Value) -> F + Send + 'static,
    F: Future<Output = ()> + Send + 'static,
{
    let (tx, mut rx) = mpsc::channel::<Value>(64);
    let task = tokio::spawn(async move {
        while let Some(v) = rx.recv().await {
            work(v).await;
            poke.notify_one();
        }
    });
    (tx, task)
}

/// Run a live view on `socket`: `pump` makes the pictures (and asks to look again when poked), `work` does one input.
pub(crate) async fn serve<P, PF, W, WF>(mut socket: WebSocket, pump: P, work: W)
where
    P: FnOnce(mpsc::Sender<Down>, Arc<Notify>) -> PF,
    PF: Future<Output = ()> + Send + 'static,
    W: Fn(Value) -> WF + Send + 'static,
    WF: Future<Output = ()> + Send + 'static,
{
    // room for one: the pump looks again only after the last picture is on its way
    let (tx, mut rx) = mpsc::channel::<Down>(1);
    let poke = Arc::new(Notify::new());
    let pumping = tokio::spawn(pump(tx, poke.clone()));
    let (input, worker) = take_input(work, poke);
    loop {
        tokio::select! {
            got = socket.recv() => match got {
                Some(Ok(Message::Text(t))) => {
                    let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                    // a pointer that moved is worth less than a press: it may be dropped when the person is ahead
                    if v["type"] == "move" {
                        let _ = input.try_send(v);
                    } else if input.send(v).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            down = rx.recv() => {
                let Some(first) = down else { break };
                let mut gone = false;
                for d in newest(first, &mut rx) {
                    gone = gone || socket.send(message(d)).await.is_err();
                }
                if gone {
                    break;
                }
            }
        }
    }
    pumping.abort();
    worker.abort();
}

#[cfg(test)]
mod tests;
