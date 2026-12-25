//! The snapshots the event log tells of, and between which of them no turn ran.

use anybot_store::Event;
use serde_json::Value;

use super::KEPT;

pub(super) fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

pub(super) fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_owned)
}

/// A snapshot the log tells of, and whether what is before it was the person's doing.
pub(super) struct Mark {
    pub tree: Option<String>,
    /// Between the mark before this one and this one no turn ran.
    pub outside: bool,
}

/// The snapshots after `seq`, in order. A restore is two: how it was, and what it was made.
pub(super) fn marks(events: &[Event], seq: u64) -> Vec<Mark> {
    let mut out = Vec::new();
    let mut running = false;
    for e in events.iter().filter(|e| e.seq >= seq) {
        let b = body(e);
        if e.data.kind == KEPT {
            let start = text(&b, "at").as_deref() == Some("start");
            // two starts in a row: the turn between them broke off, what changed was its doing
            out.push(Mark {
                tree: text(&b, "tree"),
                outside: start && !running,
            });
            running = start;
        } else {
            out.push(Mark {
                tree: text(&b, "before"),
                outside: true,
            });
            out.push(Mark {
                tree: text(&b, "after"),
                outside: false,
            });
        }
    }
    out
}
