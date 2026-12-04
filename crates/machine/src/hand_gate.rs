//! The permission gate as a hand's tools see it: every question goes to the host, which holds the rules (FR-scr-10).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Verdict};
use tokio::sync::{mpsc, oneshot};

use crate::{Msg, words};

type Waiting = HashMap<(String, u64), oneshot::Sender<Result<(), String>>>;

/// Asks the host. A call is registered when it starts on the hand and removed when it ends.
#[derive(Default)]
pub struct HandGate {
    /// The host's call id of each running call, to the id of its line.
    lines: Mutex<HashMap<String, (String, mpsc::Sender<Msg>)>>,
    waiting: Mutex<Waiting>,
    asks: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl HandGate {
    /// A call `call_id` of the host is running as `line`; its questions go out through `out`.
    pub(crate) fn begin(&self, call_id: &str, line: &str, out: mpsc::Sender<Msg>) {
        lock(&self.lines).insert(call_id.to_owned(), (line.to_owned(), out));
    }

    /// The call ended.
    pub(crate) fn end(&self, call_id: &str) {
        if let Some((line, _)) = lock(&self.lines).remove(call_id) {
            lock(&self.waiting).retain(|(l, _), _| *l != line);
        }
    }

    /// The host's answer to a question.
    pub(crate) fn answered(&self, line: &str, n: u64, allow: bool, why: String) {
        let key = (line.to_owned(), n);
        if let Some(tx) = lock(&self.waiting).remove(&key) {
            let _ = tx.send(if allow { Ok(()) } else { Err(why) });
        }
    }
}

impl Gate for HandGate {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            // a tool's own questions are named `<call id>~<something>`
            let base = call.call_id.split('~').next().unwrap_or_default();
            let line = lock(&self.lines).get(base).cloned();
            let Some((line, out)) = line else {
                return Verdict::Deny(words::not_connected());
            };
            let n = self.asks.fetch_add(1, Ordering::Relaxed);
            let (tx, rx) = oneshot::channel();
            lock(&self.waiting).insert((line.clone(), n), tx);
            let ask = Msg::Ask {
                id: line.clone(),
                n,
                args: call.args.clone(),
            };
            if out.send(ask).await.is_err() {
                lock(&self.waiting).remove(&(line, n));
                return Verdict::Deny(words::not_connected());
            }
            let mut stop = call.stop.clone();
            tokio::select! {
                got = rx => match got {
                    Ok(Ok(())) => Verdict::Allow(Permit::signed(String::new())),
                    Ok(Err(why)) => Verdict::Deny(why),
                    Err(_) => Verdict::Deny(words::not_connected()),
                },
                _ = stop.wait_for(|v| *v) => {
                    lock(&self.waiting).remove(&(line, n));
                    Verdict::Deny(words::STOPPED.to_owned())
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(id: &str) -> (GateCall, tokio::sync::watch::Sender<bool>) {
        let (tx, stop) = tokio::sync::watch::channel(false);
        let c = GateCall {
            bot_id: 1,
            thread_id: 1,
            turn_id: 1,
            step: 1,
            call_id: id.into(),
            tool: "computer".into(),
            category: Some("screen".into()),
            args: json!({"app": "calc"}),
            stop,
        };
        (c, tx)
    }

    // FR-scr-10
    #[tokio::test]
    async fn a_question_goes_to_the_host_and_its_answer_comes_back() {
        let g = HandGate::default();
        let (out, mut rx) = mpsc::channel(4);
        g.begin("c1", "line-1", out);
        let (c, _tx) = call("c1~scr0");
        let asked = g.check(&c);
        let answer = async {
            let Some(Msg::Ask { id, n, args }) = rx.recv().await else {
                return;
            };
            assert_eq!((id.as_str(), &args["app"]), ("line-1", &json!("calc")));
            g.answered(&id, n, false, "不准".into());
        };
        let (v, ()) = tokio::join!(asked, answer);
        assert_eq!(v, Verdict::Deny("不准".into()));
        let (c, _tx) = call("c1~scr1");
        let asked = g.check(&c);
        let answer = async {
            if let Some(Msg::Ask { id, n, .. }) = rx.recv().await {
                g.answered(&id, n, true, String::new());
            }
        };
        let (v, ()) = tokio::join!(asked, answer);
        assert!(matches!(v, Verdict::Allow(_)));
    }

    #[tokio::test]
    async fn a_question_of_a_call_that_is_not_running_or_that_is_stopped_is_refused() {
        let g = HandGate::default();
        let (c, _tx) = call("nope~x");
        assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
        let (out, _rx) = mpsc::channel(4);
        g.begin("c2", "line-2", out);
        let (c, tx) = call("c2~x");
        let w = g.check(&c);
        let stopper = async {
            let _ = tx.send(true);
        };
        let (v, ()) = tokio::join!(w, stopper);
        assert!(matches!(v, Verdict::Deny(_)));
        g.end("c2");
        let (c, _tx) = call("c2~y");
        assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
    }
}
