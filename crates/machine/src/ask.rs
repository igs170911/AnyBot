//! A hand asking the host while a call runs: the questions only the host can answer (FR-mach-23, FR-sec-18).
//!
//! A tool on a hand has no permission gate and no vault of its own. When the
//! browser there is about to open a page, or fill a password, it asks the host
//! over the same line the call came on: the host's gate judges (the card shows
//! in the host's chat), and a secret goes over once, for the one field.

mod remote;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use crate::hub::lock;
use crate::{Msg, words};

pub use remote::{RemoteFills, RemoteGate, RemotePostCheck};

/// Ask the host's gate about a step (`tool`, `category`, `args`); the answer says `allow` and why not.
pub const GATE: &str = "gate";
/// What the secret `secret` is, without its value.
pub const SECRET_INFO: &str = "secret_info";
/// Read `text` before it is sent, as the host's check does; the answer is `ok`, `refused` (with why) or `error`.
pub const CHECK: &str = "check";
/// The text of `field` of the secret `secret`, for `purpose`; once per approval.
pub const REVEAL: &str = "reveal";

/// The id of the call a question is about: a gate call id may carry a suffix after `~`.
fn call_of(call_id: &str) -> &str {
    call_id.split('~').next().unwrap_or(call_id)
}

struct Shared {
    /// To the host, while a session is up.
    out: std::sync::Mutex<Option<mpsc::Sender<Msg>>>,
    /// Questions waiting for an answer.
    open: std::sync::Mutex<HashMap<u64, oneshot::Sender<Value>>>,
    /// The id of each running call on the wire, by the id its tools know it by.
    calls: std::sync::Mutex<HashMap<String, String>>,
    next: AtomicU64,
    /// The newest event of the log that has been looked at for progress lines.
    forwarded: tokio::sync::watch::Sender<u64>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            out: std::sync::Mutex::default(),
            open: std::sync::Mutex::default(),
            calls: std::sync::Mutex::default(),
            next: AtomicU64::new(0),
            forwarded: tokio::sync::watch::channel(0).0,
        }
    }
}

/// What the tools of a hand use to ask the host. Cheap to clone.
#[derive(Clone, Default)]
pub struct Asker {
    inner: Arc<Shared>,
}

impl std::fmt::Debug for Asker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Asker")
    }
}

impl Asker {
    /// A session is up: questions go out on `out`.
    pub(crate) fn begin(&self, out: mpsc::Sender<Msg>) {
        *lock(&self.inner.out) = Some(out);
    }

    /// The session ended: waiting questions find the line closed.
    pub(crate) fn end(&self) {
        *lock(&self.inner.out) = None;
        lock(&self.inner.open).clear();
        lock(&self.inner.calls).clear();
    }

    /// The call `id` of the wire runs tools that know it as `call_id`.
    pub(crate) fn track(&self, call_id: &str, id: &str) {
        lock(&self.inner.calls).insert(call_id.to_owned(), id.to_owned());
    }

    /// The call is over.
    pub(crate) fn untrack(&self, call_id: &str) {
        lock(&self.inner.calls).remove(call_id);
    }

    /// The id on the wire of the running call that its tools know as `call_id`.
    pub(crate) fn wire_id(&self, call_id: &str) -> Option<String> {
        lock(&self.inner.calls).get(call_id).cloned()
    }

    /// The progress forwarder has dealt with every event up to `seq`.
    pub(crate) fn mark_forwarded(&self, seq: u64) {
        self.inner.forwarded.send_replace(seq);
    }

    /// Wait (a little) until the progress forwarder has dealt with event `seq`.
    pub(crate) async fn wait_forwarded(&self, seq: u64) {
        let mut seen = self.inner.forwarded.subscribe();
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            seen.wait_for(|done| *done >= seq),
        )
        .await;
    }

    /// The host answered `req`.
    pub(crate) fn answered(&self, req: u64, body: Value) {
        if let Some(tx) = lock(&self.inner.open).remove(&req) {
            let _ = tx.send(body);
        }
    }

    /// Ask the host `what` about the call `call_id` and wait for the answer.
    pub async fn ask(&self, call_id: &str, what: &str, body: Value) -> Result<Value, String> {
        let id = lock(&self.inner.calls)
            .get(call_of(call_id))
            .cloned()
            .ok_or_else(|| words::host_gone().to_owned())?;
        let out = lock(&self.inner.out)
            .clone()
            .ok_or_else(|| words::host_gone().to_owned())?;
        let req = self.inner.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        lock(&self.inner.open).insert(req, tx);
        let msg = Msg::Ask {
            id,
            req,
            what: what.to_owned(),
            body,
        };
        if out.send(msg).await.is_err() {
            lock(&self.inner.open).remove(&req);
            return Err(words::host_gone().to_owned());
        }
        rx.await.map_err(|_| words::host_gone().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn a_question_goes_out_with_the_wire_id_of_its_call_and_the_answer_comes_back() {
        let asker = Asker::default();
        let (tx, mut rx) = mpsc::channel(4);
        asker.begin(tx);
        asker.track("c1", "c1-7");
        let a = asker.clone();
        let task = tokio::spawn(async move { a.ask("c1~nav2", GATE, json!({"x": 1})).await });
        let Some(Msg::Ask { id, req, what, .. }) = rx.recv().await else {
            unreachable!("no question");
        };
        assert_eq!((id.as_str(), what.as_str()), ("c1-7", GATE));
        asker.answered(req, json!({"allow": true}));
        assert_eq!(task.await.ok(), Some(Ok(json!({"allow": true}))));
    }

    #[tokio::test]
    async fn no_session_or_an_unknown_call_or_a_session_that_ends_gives_an_error() {
        let asker = Asker::default();
        assert!(asker.ask("c1", GATE, json!({})).await.is_err());
        let (tx, _rx) = mpsc::channel(4);
        asker.begin(tx);
        assert!(asker.ask("c1", GATE, json!({})).await.is_err());
        asker.track("c1", "c1-1");
        let a = asker.clone();
        let task = tokio::spawn(async move { a.ask("c1", GATE, json!({})).await });
        tokio::task::yield_now().await;
        asker.end();
        assert!(task.await.is_ok_and(|r| r.is_err()));
    }
}
