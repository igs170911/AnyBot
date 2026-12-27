//! A minimal Chrome DevTools Protocol client: JSON commands and events over one WebSocket.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;

use crate::error::{Error, Result};

#[cfg(test)]
mod tests;

/// How long a command may take before it counts as lost.
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Who waits for which answer; `None` once the connection is over, when nobody may wait any more (INV-br-1).
type Pending = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Result<Value>>>>>>;

/// One event the browser sent.
#[derive(Debug, Clone)]
pub struct Event {
    /// The event's name, such as `Page.frameNavigated`.
    pub method: String,
    /// Its parameters.
    pub params: Value,
    /// The session (tab) it belongs to; none for the browser itself.
    pub session: Option<String>,
}

/// A connection to a browser's DevTools endpoint. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Cdp {
    out: mpsc::UnboundedSender<String>,
    events: broadcast::Sender<Event>,
    next: Arc<AtomicU64>,
    pending: Pending,
    timeout: Duration,
    persons: bool,
}

fn fail_all(pending: &Pending) {
    if let Ok(mut m) = pending.lock() {
        for (_, tx) in m.take().into_iter().flatten() {
            let _ = tx.send(Err(Error::Closed));
        }
    }
}

fn dispatch(text: &str, pending: &Pending, events: &broadcast::Sender<Event>) {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return;
    };
    if let Some(id) = v.get("id").and_then(Value::as_u64) {
        let tx = pending
            .lock()
            .ok()
            .and_then(|mut m| m.as_mut()?.remove(&id));
        if let Some(tx) = tx {
            let reply = match v.get("error") {
                // DevTools: {error: {message}}; WebDriver BiDi: {error: "code", message}
                Some(e) => Err(Error::Cdp(
                    e.get("message")
                        .or_else(|| v.get("message"))
                        .or(Some(e))
                        .and_then(Value::as_str)
                        .unwrap_or("error")
                        .to_owned(),
                )),
                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
            };
            let _ = tx.send(reply);
        }
    } else if let Some(method) = v.get("method").and_then(Value::as_str) {
        let _ = events.send(Event {
            method: method.to_owned(),
            params: v.get("params").cloned().unwrap_or(Value::Null),
            session: v
                .get("sessionId")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }
}

impl Cdp {
    /// Connect to the `ws://` address the browser printed.
    pub async fn connect(url: &str) -> Result<Self> {
        let (ws, _) = tokio_tungstenite::connect_async(url)
            .await
            .map_err(|e| Error::Cdp(e.to_string()))?;
        let (mut sink, mut stream) = ws.split();
        let (out, mut rx) = mpsc::unbounded_channel::<String>();
        let (events, _) = broadcast::channel(512);
        let pending: Pending = Arc::new(Mutex::new(Some(HashMap::new())));
        tokio::spawn(async move {
            while let Some(text) = rx.recv().await {
                if sink.send(Message::text(text)).await.is_err() {
                    break;
                }
            }
        });
        let (p, ev) = (pending.clone(), events.clone());
        tokio::spawn(async move {
            while let Some(Ok(msg)) = stream.next().await {
                if let Message::Text(t) = msg {
                    dispatch(t.as_str(), &p, &ev);
                }
            }
            fail_all(&p);
        });
        Ok(Self {
            out,
            events,
            next: Arc::new(AtomicU64::new(1)),
            pending,
            timeout: CALL_TIMEOUT,
            persons: false,
        })
    }

    /// Mark this as a connection to the person's own browser: only the Bot's own pages are touched on it.
    #[must_use]
    pub(crate) fn of_person(mut self) -> Self {
        self.persons = true;
        self
    }

    /// Whether the browser is the person's own, not one started for the Bot.
    pub(crate) fn is_persons(&self) -> bool {
        self.persons
    }

    /// The same connection with another time a command may take.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Send a command to the browser, or to the tab `session`, and wait for its answer.
    pub async fn call(&self, method: &str, params: Value, session: Option<&str>) -> Result<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        match self.pending.lock() {
            Ok(mut m) => match m.as_mut() {
                Some(m) => m.insert(id, tx),
                None => return Err(Error::Closed),
            },
            Err(_) => return Err(Error::Closed),
        };
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = json!(s);
        }
        if self.out.send(msg.to_string()).is_err() {
            return Err(Error::Closed);
        }
        match tokio::time::timeout(self.timeout, rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err(Error::Closed),
            Err(_) => {
                if let Ok(mut m) = self.pending.lock()
                    && let Some(m) = m.as_mut()
                {
                    m.remove(&id);
                }
                Err(Error::Timeout(method.to_owned()))
            }
        }
    }

    /// Every event from now on (all tabs; filter by `session`).
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    /// Whether the connection is gone.
    pub fn is_closed(&self) -> bool {
        // the browser hung up: nobody waits any more, though nothing has failed to be sent yet
        self.out.is_closed() || self.pending.lock().map_or(true, |m| m.is_none())
    }
}
