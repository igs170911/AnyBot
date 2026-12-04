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
pub(crate) async fn forward(db: Db, asker: Asker, out: mpsc::Sender<Msg>) {
    let mut seen = db.subscribe();
    loop {
        let seq = match seen.recv().await {
            Ok(seq) => seq,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        let Ok(events) = db.read_since(seq.saturating_sub(1), 1).await else {
            continue;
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
    }
}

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
        tokio::spawn(forward(s.db.clone(), asker, tx));
        tokio::task::yield_now().await;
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
