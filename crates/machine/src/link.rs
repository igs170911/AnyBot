//! A connection as two channels of text frames, so the host and the hand are written once whatever carries the frames.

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
}

impl Link {
    /// Send `msg`; `false` when the connection is gone.
    pub async fn send(&self, msg: &Msg) -> bool {
        self.tx.send(msg.to_text()).await.is_ok()
    }

    /// Two ends of a connection that never left this program (tests).
    pub fn pair() -> (Self, Self) {
        let (a_tx, b_rx) = mpsc::channel(256);
        let (b_tx, a_rx) = mpsc::channel(256);
        (Self { rx: a_rx, tx: a_tx }, Self { rx: b_rx, tx: b_tx })
    }
}

/// Carry a WebSocket as a [`Link`]: text frames only, pings answered by the library.
pub fn link_of<S, E>(ws: S) -> Link
where
    S: Stream<Item = Result<Message, E>> + Sink<Message> + Send + Unpin + 'static,
    E: Send + 'static,
{
    let (mut sink, mut stream) = ws.split();
    let (in_tx, rx) = mpsc::channel::<String>(256);
    let (tx, mut out_rx) = mpsc::channel::<String>(256);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                got = stream.next() => match got {
                    Some(Ok(Message::Text(t))) => {
                        if in_tx.send(t.as_str().to_owned()).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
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
    Link { rx, tx }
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
