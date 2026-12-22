//! Background commands of a hand in the host's log, through restarts of either side.

use std::sync::Arc;
use std::time::Duration;

use anybot_machine::{Asker, Hand as Runner, HandRules, Saved, SessionCheck, Timing};
use anybot_store::{Event, NewEvent};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::support::{Connected, caps, connected, ok, rig_on};

fn quick() -> Timing {
    Timing {
        beat: Duration::from_millis(100),
        dead: Duration::from_millis(400),
        backoff_start: Duration::from_millis(50),
        backoff_max: Duration::from_millis(200),
    }
}

fn job(c: &Connected, kind: &str, body: &Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(c.bot);
    e.thread_id = Some(c.thread);
    e
}

/// The hand's tools put a command in the background; its seq in the hand's log.
async fn starts(c: &Connected, id: u64) -> u64 {
    let b = json!({ "id": id, "command": "render.sh", "interactive": false });
    ok(c._hand.db.append(job(c, "job.started", &b)).await, "start")
}

/// It ends by itself.
async fn ends(c: &Connected, id: u64, started: u64) {
    let b = json!({ "id": id, "command": "render.sh", "exit": 0, "secs": 9, "by": null, "started_seq": started });
    ok(c._hand.db.append(job(c, "job.ended", &b)).await, "end");
}

fn body(e: &Event) -> Value {
    ok(serde_json::from_str(&e.data.body), "body")
}

/// The host's `kind` events of the conversation, once there are `n`.
async fn on_host(c: &Connected, kind: &str, n: usize) -> Vec<Event> {
    let mut got = Vec::new();
    for _ in 0..100 {
        let read = c.rig.db.thread_events_of_kind(c.thread, kind, 0, u64::MAX);
        got = ok(read.await, "read");
        if got.len() >= n {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    unreachable!("only {} {kind} on the host", got.len());
}

async fn gone(c: &Connected) {
    for _ in 0..100 {
        if !c.rig.hub.is_online(c.machine) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    unreachable!("still online");
}

/// The hand's program starts again on the same folder.
async fn hand_again(c: &Connected) -> watch::Sender<bool> {
    let h = &c._hand;
    let saved = Saved::load(&h.dir).unwrap_or_else(|| unreachable!("not paired"));
    let key = h.vault.reveal_for_request(&h.db, saved.key_secret_id).await;
    let key = ok(key, "key").unwrap_or_default();
    let rules = Arc::new(HandRules::new(&h.dir, h.dir.clone()));
    let runner = Runner::new(
        (saved, key, caps()),
        (h.db.clone(), h.dir.clone()),
        Vec::new(),
        (SessionCheck::default(), Asker::default(), rules),
        quick(),
    );
    let (stop, stop_rx) = watch::channel(false);
    tokio::spawn(async move { runner.run(stop_rx).await });
    c.wait_online().await;
    stop
}

// INV-job-2
#[tokio::test]
async fn a_command_that_ends_after_the_host_restarted_is_still_that_command() {
    let c = connected("jobs-host-restart", quick(), Vec::new).await;
    let on_hand = starts(&c, 1).await;
    let started = on_host(&c, "job.started", 1).await[0].seq;
    let port: u16 = ok(c.rig.addr.rsplit(':').next().unwrap_or("").parse(), "port");
    c.rig.shut();
    gone(&c).await;
    // the hub is a new one; the log is all the host kept
    let back = rig_on(c.rig.db.clone(), &c.certs, quick(), port).await;
    ends(&c, 1, on_hand).await;
    let ended = on_host(&c, "job.ended", 1).await;
    assert_eq!(body(&ended[0])["started_seq"], started);
    assert_eq!(body(&ended[0])["exit"], 0);
    drop(back);
}

// INV-job-2
#[tokio::test]
async fn a_restarted_hand_says_which_commands_ended_and_which_it_lost() {
    let c = connected("jobs-hand-restart", quick(), Vec::new).await;
    let done = starts(&c, 1).await;
    starts(&c, 2).await;
    let started = on_host(&c, "job.started", 2).await;
    let _ = c.stop.send(true);
    gone(&c).await;
    // one ends while the line is down, the other dies with the program
    ends(&c, 1, done).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    let stop = hand_again(&c).await;
    let ended: Vec<Value> = on_host(&c, "job.ended", 2).await.iter().map(body).collect();
    assert_eq!(ended[0]["started_seq"], started[0].seq);
    assert_eq!(ended[0]["by"], Value::Null);
    assert_eq!(ended[1]["started_seq"], started[1].seq);
    assert_eq!(ended[1]["by"], "restart");
    // and only once, however often it starts
    let _ = stop.send(true);
    gone(&c).await;
    let _stop = hand_again(&c).await;
    let third = starts(&c, 3).await;
    ends(&c, 3, third).await;
    assert_eq!(on_host(&c, "job.ended", 3).await.len(), 3);
    assert_eq!(on_host(&c, "job.started", 3).await.len(), 3);
}
