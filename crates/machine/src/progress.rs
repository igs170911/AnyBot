//! The output a command has so far, from the hand's own event log back to the host (FR-mach-8).
//!
//! A tool writes `tool.progress` events for its call; on a hand nobody reads
//! them, so the hand sends each one to the host as a [`Msg::Stream`] of kind
//! [`PROGRESS`], the same message the screen's picture will use.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anybot_store::{Db, Event};
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc};

use crate::proto::{JOB_EVENT, PROGRESS};
use crate::{Asker, Msg};

/// Uninitialized job cursor sentinel: first connection starts from the current tail.
pub(crate) const UNSET_CURSOR: u64 = u64::MAX;

/// Send every `tool.progress` of a running call and every `job.*` event to the host until the session ends.
/// Events up to `from` are older than the session and are left alone.
#[cfg(test)]
pub(crate) async fn forward(db: Db, asker: Asker, out: mpsc::Sender<Msg>, from: u64) {
    forward_from(db, asker, out, from, Arc::new(AtomicU64::new(from))).await;
}

/// Same as `forward`, but tracks forwarded `job.*` sequence numbers in `job_cursor`
/// so a brief disconnect never drops a `job.ended` written while offline.
pub(crate) async fn forward_from(
    db: Db,
    asker: Asker,
    out: mpsc::Sender<Msg>,
    from: u64,
    job_cursor: Arc<AtomicU64>,
) {
    let mut seen = db.subscribe();
    let _ = job_cursor.compare_exchange(UNSET_CURSOR, from, Ordering::Relaxed, Ordering::Relaxed);
    let mut last = job_cursor.load(Ordering::Relaxed).min(from);
    asker.mark_forwarded(from);
    loop {
        while let Ok(events) = db.read_since(last, 200).await {
            let Some(newest) = events.last().map(|e| e.seq) else {
                break;
            };
            for e in &events {
                if !forward_one(e, from, &asker, &job_cursor, &out).await {
                    return;
                }
            }
            last = newest;
            asker.mark_forwarded(last.max(from));
        }
        // a lag only means several events came at once: they are read from the log above
        if let Err(broadcast::error::RecvError::Closed) = seen.recv().await {
            return;
        }
    }
}

async fn forward_one(
    e: &Event,
    from: u64,
    asker: &Asker,
    job_cursor: &AtomicU64,
    out: &mpsc::Sender<Msg>,
) -> bool {
    if e.seq > from && e.data.kind == "tool.progress" {
        return send_progress(e, asker, out).await;
    }
    if matches!(e.data.kind.as_str(), "job.started" | "job.ended")
        && e.seq > job_cursor.load(Ordering::Relaxed)
    {
        if !send_job(e, out).await {
            return false;
        }
        job_cursor.store(e.seq, Ordering::Relaxed);
    }
    true
}

async fn send_progress(e: &Event, asker: &Asker, out: &mpsc::Sender<Msg>) -> bool {
    let Ok(body) = serde_json::from_str::<Value>(&e.data.body) else {
        return true;
    };
    let call = body["id"].as_str().unwrap_or_default();
    let Some(id) = asker.wire_id(call) else {
        return true;
    };
    let msg = Msg::Stream {
        id,
        kind: PROGRESS.to_owned(),
        data: body["text"].as_str().unwrap_or_default().to_owned(),
    };
    out.send(msg).await.is_ok()
}

async fn send_job(e: &Event, out: &mpsc::Sender<Msg>) -> bool {
    let (Some(bot_id), Some(thread_id)) = (e.data.bot_id, e.data.thread_id) else {
        return true;
    };
    let Ok(body) = serde_json::from_str::<Value>(&e.data.body) else {
        return true;
    };
    let payload = json!({
        "kind": e.data.kind,
        "body": body,
        "hand_seq": e.seq,
    });
    let msg = Msg::Stream {
        id: format!("{bot_id}:{thread_id}"),
        kind: JOB_EVENT.to_owned(),
        data: payload.to_string(),
    };
    out.send(msg).await.is_ok()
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

    #[tokio::test]
    async fn job_events_are_forwarded_and_resume_across_reconnect() {
        let s = setup("machine-progress-jobs", 0).await;
        let cursor = Arc::new(AtomicU64::new(UNSET_CURSOR));
        let asker = Asker::default();
        let (tx, mut rx) = mpsc::channel(8);
        asker.begin(tx.clone());
        let from = s.db.tail_seq().await.unwrap_or(0);
        let task = tokio::spawn(forward_from(
            s.db.clone(),
            asker.clone(),
            tx,
            from,
            cursor.clone(),
        ));
        let mut started = anybot_store::NewEvent::new(
            "job.started",
            "bot",
            json!({"id": 7, "command": "render.sh", "interactive": false}).to_string(),
        );
        started.bot_id = Some(s.bot);
        started.thread_id = Some(s.thread);
        let hand_seq = s.db.append(started).await.unwrap();
        let got = tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv())
            .await
            .unwrap()
            .unwrap();
        let Msg::Stream { id, kind, data } = got else {
            panic!("expected stream frame");
        };
        assert_eq!(id, format!("{}:{}", s.bot, s.thread));
        assert_eq!(kind, JOB_EVENT);
        let payload: Value = serde_json::from_str(&data).unwrap();
        assert_eq!(payload["kind"], "job.started");
        assert_eq!(payload["hand_seq"], hand_seq);

        // Simulate disconnect: drop the forwarder, write job.ended while offline, then reconnect.
        drop(rx);
        task.abort();
        let mut ended = anybot_store::NewEvent::new(
            "job.ended",
            "bot",
            json!({
                "id": 7,
                "command": "render.sh",
                "exit": 0,
                "secs": 30,
                "by": null,
                "started_seq": hand_seq,
                "tail": "saved /tmp/out.wav"
            })
            .to_string(),
        );
        ended.bot_id = Some(s.bot);
        ended.thread_id = Some(s.thread);
        let _ = s.db.append(ended).await.unwrap();

        let (tx2, mut rx2) = mpsc::channel(8);
        let asker2 = Asker::default();
        asker2.begin(tx2.clone());
        let from2 = s.db.tail_seq().await.unwrap_or(0);
        let task2 = tokio::spawn(forward_from(s.db.clone(), asker2, tx2, from2, cursor));
        let got2 = tokio::time::timeout(std::time::Duration::from_secs(5), rx2.recv())
            .await
            .unwrap()
            .unwrap();
        task2.abort();
        let Msg::Stream { kind, data, .. } = got2 else {
            panic!("expected stream frame after reconnect");
        };
        assert_eq!(kind, JOB_EVENT);
        let payload2: Value = serde_json::from_str(&data).unwrap();
        assert_eq!(payload2["kind"], "job.ended");
        assert_eq!(payload2["body"]["tail"], "saved /tmp/out.wav");
    }
}
