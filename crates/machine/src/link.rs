//! A connection as channels of text frames (the messages) and of binary frames (the live video of a hand's
//! screen), so the host and the hand are written once whatever carries the frames.

use futures_util::{Sink, SinkExt, Stream, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::Msg;

/// Frames in and frames out. The connection is over when `rx` ends.
#[derive(Debug)]
pub struct Link {
    /// What the other side sent.
    pub rx: mpsc::Receiver<String>,
    /// What to send; dropping it closes the connection.
    pub tx: mpsc::Sender<String>,
    /// The binary frames the other side sent.
    pub media_rx: mpsc::Receiver<Vec<u8>>,
    /// Binary frames to send (the video of a screen); a full queue makes the sender wait.
    pub media_tx: mpsc::Sender<Vec<u8>>,
}

/// How many video frames wait to be sent: more means the line is slow and the sender must wait.
const MEDIA_QUEUE: usize = 8;

impl Link {
    /// Send `msg`; `false` when the connection is gone.
    pub async fn send(&self, msg: &Msg) -> bool {
        self.tx.send(msg.to_text()).await.is_ok()
    }

    /// Two ends of a connection that never left this program (tests).
    pub fn pair() -> (Self, Self) {
        let (a_tx, b_rx) = mpsc::channel(256);
        let (b_tx, a_rx) = mpsc::channel(256);
        let (am_tx, bm_rx) = mpsc::channel(MEDIA_QUEUE);
        let (bm_tx, am_rx) = mpsc::channel(MEDIA_QUEUE);
        (
            Self {
                rx: a_rx,
                tx: a_tx,
                media_rx: am_rx,
                media_tx: am_tx,
            },
            Self {
                rx: b_rx,
                tx: b_tx,
                media_rx: bm_rx,
                media_tx: bm_tx,
            },
        )
    }
}

/// Carry a WebSocket as a [`Link`]: text frames are messages, binary frames are video; pings answered by the library.
pub fn link_of<S, E>(ws: S) -> Link
where
    S: Stream<Item = Result<Message, E>> + Sink<Message> + Send + Unpin + 'static,
    E: Send + 'static,
{
    let (mut sink, mut stream) = ws.split();
    let (in_tx, rx) = mpsc::channel::<String>(256);
    let (tx, mut out_rx) = mpsc::channel::<String>(256);
    let (media_in, media_rx) = mpsc::channel::<Vec<u8>>(MEDIA_QUEUE);
    let (media_tx, mut media_out) = mpsc::channel::<Vec<u8>>(MEDIA_QUEUE);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                got = stream.next() => match got {
                    Some(Ok(Message::Text(t))) => {
                        if in_tx.send(t.as_str().to_owned()).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Binary(b))) => {
                        if media_in.send(b.to_vec()).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                Some(video) = media_out.recv() => {
                    if sink.send(Message::binary(video)).await.is_err() {
                        break;
                    }
                }
                out = out_rx.recv() => match out {
                    Some(text) => {
                        if sink.send(Message::text(text)).await.is_err() {
                            break;
                        }
                    }
                    None => {
                        let _ = sink.send(Message::Close(None)).await;
                        break;
                    }
                },
            }
        }
    });
    Link {
        rx,
        tx,
        media_rx,
        media_tx,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn messages_cross_a_pair_and_closing_one_end_ends_the_other() {
        let (a, mut b) = Link::pair();
        assert!(a.send(&Msg::Beat).await);
        assert_eq!(Msg::parse(&b.rx.recv().await.unwrap()), Some(Msg::Beat));
        drop(a);
        assert!(b.rx.recv().await.is_none());
        assert!(!b.send(&Msg::Beat).await);
    }
}
