//! The output a command has so far, from the hand's own event log back to the host (FR-mach-8).
//!
//! A tool writes `tool.progress` events for its call; on a hand nobody reads
//! them, so the hand sends each one to the host as a [`Msg::Stream`] of kind
//! [`PROGRESS`], the same message the screen's picture will use.

use anybot_store::Db;
use serde_json::Value;
use tokio::sync::{broadcast, mpsc};

use crate::proto::PROGRESS;
use crate::{Asker, Msg};

/// Send every `tool.progress` of a running call to the host until the session ends.
/// Events up to `from` are older than the session and are left alone.
pub(crate) async fn forward(db: Db, asker: Asker, out: mpsc::Sender<Msg>, from: u64) {
    let mut seen = db.subscribe();
    let mut last = from;
    asker.mark_forwarded(last);
    loop {
        while let Ok(events) = db.read_since(last, 200).await {
            let Some(newest) = events.last().map(|e| e.seq) else {
                break;
            };
            for e in events.iter().filter(|e| e.data.kind == "tool.progress") {
                let Ok(body) = serde_json::from_str::<Value>(&e.data.body) else {
                    continue;
                };
                let call = body["id"].as_str().unwrap_or_default();
                let Some(id) = asker.wire_id(call) else {
                    continue;
                };
                let msg = Msg::Stream {
                    id,
                    kind: PROGRESS.to_owned(),
                    data: body["text"].as_str().unwrap_or_default().to_owned(),
                };
                if out.send(msg).await.is_err() {
                    return;
                }
            }
            last = newest;
            asker.mark_forwarded(last);
        }
        // a lag only means several events came at once: they are read from the log above
        if let Err(broadcast::error::RecvError::Closed) = seen.recv().await {
            return;
        }
    }
}

/// Wait until everything the tools wrote to the log so far has been sent, so a call's last line is never behind its `Done`.
pub(crate) async fn flush(db: &Db, asker: &Asker) {
    let tail = db.tail_seq().await.unwrap_or(0);
    asker.wait_forwarded(tail).await;
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::setup;

    use super::*;

    #[tokio::test]
    async fn what_a_command_prints_so_far_goes_to_the_host_as_a_stream() {
        let s = setup("machine-progress", 0).await;
        let asker = Asker::default();
        let (tx, mut rx) = mpsc::channel(8);
        asker.begin(tx.clone());
        asker.track("c1", "c1-9");
        let from = s.db.tail_seq().await.unwrap_or(0);
        tokio::spawn(forward(s.db.clone(), asker, tx, from));
        let (ctx, _stop) = s.ctx("c1");
        ctx.progress("line 1").await;
        let got = tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv()).await;
        assert_eq!(
            got.ok().flatten(),
            Some(Msg::Stream {
                id: "c1-9".into(),
                kind: PROGRESS.into(),
                data: "line 1".into()
            })
        );
    }
}
