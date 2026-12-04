//! The calls a session has sent and not had an answer to.

use std::collections::HashMap;
use std::sync::Mutex;

use tokio::sync::mpsc;

use crate::Msg;
use crate::hub::lock;

/// The open calls of one session: what the hand says about each goes to whoever waits for it.
#[derive(Default)]
pub(crate) struct Pending {
    open: Mutex<HashMap<String, mpsc::UnboundedSender<Msg>>>,
}

/// The id a message from the hand is about.
fn call_of(msg: &Msg) -> Option<&str> {
    match msg {
        Msg::Done { id, .. }
        | Msg::Chunk { id, .. }
        | Msg::Rechecked { id, .. }
        | Msg::Blob { id, .. }
        | Msg::Stream { id, .. }
        | Msg::Ask { id, .. } => Some(id),
        _ => None,
    }
}

impl Pending {
    /// Start waiting for the answers to call `id`.
    pub fn open(&self, id: &str) -> mpsc::UnboundedReceiver<Msg> {
        let (tx, rx) = mpsc::unbounded_channel();
        lock(&self.open).insert(id.to_owned(), tx);
        rx
    }

    /// Stop waiting for call `id`.
    pub fn close(&self, id: &str) {
        lock(&self.open).remove(id);
    }

    /// A message from the hand about a call.
    pub fn route(&self, msg: Msg) {
        let Some(id) = call_of(&msg) else { return };
        if let Some(tx) = lock(&self.open).get(id) {
            let _ = tx.send(msg);
        }
    }

    /// The session ended: every waiting call finds its line closed.
    pub fn fail_all(&self) {
        lock(&self.open).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn answers_reach_the_call_they_are_about_and_a_dead_session_closes_them() {
        let p = Pending::default();
        let mut a = p.open("a");
        let mut b = p.open("b");
        p.route(Msg::Stream {
            id: "a".into(),
            kind: "progress".into(),
            data: "x".into(),
        });
        p.route(Msg::Beat);
        p.route(Msg::Stream {
            id: "zzz".into(),
            kind: "progress".into(),
            data: "lost".into(),
        });
        assert!(matches!(a.recv().await, Some(Msg::Stream { .. })));
        assert!(b.try_recv().is_err());
        p.close("a");
        assert!(a.recv().await.is_none());
        p.fail_all();
        assert!(b.recv().await.is_none());
    }
}
