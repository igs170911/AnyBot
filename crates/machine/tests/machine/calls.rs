//! Calls to a hand over real TLS and WebSocket: results, big results, cancel, the permit, offline, reconnect.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anybot_machine::{Msg, Timing};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::json;

use super::support::{Connected, Fake, connected, rig_on};

fn echo() -> Arc<dyn anybot_tools::Tool> {
    Fake::tool("echo", |args, _ctx| {
        Box::pin(async move {
            ToolOutput::ok(format!(
                "echo {}",
                args["text"].as_str().unwrap_or_default()
            ))
            .with_detail(json!({"n": 1}))
        })
    })
}

async fn call(c: &Connected, tool: &str, args: serde_json::Value, id: &str) -> ToolOutput {
    let (ctx, _stop) = c.ctx(id);
    c.rig.hub.call(c.machine, tool, args, ctx).await
}

// FR-mach-8
#[tokio::test]
async fn a_call_runs_on_the_hand_and_comes_back_with_its_detail() {
    let c = connected("call-echo", Timing::default(), || vec![echo()]).await;
    let out = call(&c, "echo", json!({"text": "hi"}), "c1").await;
    assert_eq!(out, ToolOutput::ok("echo hi").with_detail(json!({"n": 1})));
    let missing = call(&c, "nope", json!({}), "c2").await;
    assert!(missing.is_error);
}

// NFR-mach-1
#[tokio::test]
async fn the_trip_to_the_hand_and_back_takes_under_50_ms() {
    let c = connected("call-speed", Timing::default(), || vec![echo()]).await;
    let began = Instant::now();
    for i in 0..100 {
        let out = call(&c, "echo", json!({"text": "x"}), &format!("c{i}")).await;
        assert!(!out.is_error);
    }
    let each = began.elapsed() / 100;
    assert!(each < Duration::from_millis(50), "{each:?} per call");
}

#[tokio::test]
async fn a_big_result_comes_in_pieces_and_joins_back() {
    let big = Fake::tool("big", |_a, _c| {
        Box::pin(async { ToolOutput::ok("字".repeat(500_000)) })
    });
    let c = connected("call-big", Timing::default(), || vec![big]).await;
    let out = call(&c, "big", json!({}), "c1").await;
    assert_eq!(out.text.chars().count(), 500_000);
    assert!(!out.is_error);
}

#[tokio::test]
async fn stop_reaches_the_tool_on_the_hand() {
    let saw = Arc::new(AtomicUsize::new(0));
    let s = saw.clone();
    let slow = Fake::tool("slow", move |_a, mut ctx| {
        let s = s.clone();
        Box::pin(async move {
            ctx.cancelled().await;
            s.fetch_add(1, Ordering::SeqCst);
            ToolOutput::error("stopped on the hand")
        })
    });
    let c = connected("call-stop", Timing::default(), || vec![slow]).await;
    let (ctx, stop) = c.ctx("c1");
    let hub = c.rig.hub.clone();
    let machine = c.machine;
    let run = tokio::spawn(async move { hub.call(machine, "slow", json!({}), ctx).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    stop.send(true).unwrap();
    let out = run.await.unwrap();
    assert_eq!(out.text, "stopped on the hand");
    assert_eq!(saw.load(Ordering::SeqCst), 1);
}

// FR-mach-8, NFR-sys-15
#[tokio::test]
async fn the_hand_refuses_a_call_without_the_hosts_permit() {
    let ran = Arc::new(AtomicUsize::new(0));
    let r = ran.clone();
    let count = Fake::tool("count", move |_a, _c| {
        let r = r.clone();
        Box::pin(async move {
            r.fetch_add(1, Ordering::SeqCst);
            ToolOutput::ok("ran")
        })
    });
    let c = connected("call-permit", Timing::default(), || vec![count]).await;
    // sent straight to the hand: no permit, or one signed with a key of another session
    let bad = |id: &str, permit: String| Msg::Call {
        id: id.into(),
        tool: "count".into(),
        args: json!({}),
        permit,
        bot_id: c.bot,
        thread_id: c.thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        deny_read: Vec::new(),
        deny_write: Vec::new(),
        sees: false,
    };
    let forged = anybot_machine::sign(
        "another-session",
        c.bot,
        "p2",
        "count",
        &json!({}),
        i64::MAX / 2,
    );
    assert!(c.rig.hub.send_to(c.machine, bad("p1", String::new())).await);
    assert!(c.rig.hub.send_to(c.machine, bad("p2", forged)).await);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        ran.load(Ordering::SeqCst),
        0,
        "it ran without a good permit"
    );
    // the same tool through the host runs
    let out = call(&c, "count", json!({}), "c3").await;
    assert_eq!(out.text, "ran");
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

// FR-mach-14
#[tokio::test]
async fn a_hand_that_is_gone_answers_offline_at_once() {
    let c = connected("call-offline", Timing::default(), || vec![echo()]).await;
    let _ = c.stop.send(true);
    for _ in 0..50 {
        if !c.rig.hub.is_online(c.machine) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let began = Instant::now();
    let out = call(&c, "echo", json!({"text": "x"}), "c1").await;
    assert!(out.is_error && out.text.contains("nas"), "{}", out.text);
    assert!(began.elapsed() < Duration::from_secs(1));
}

// NFR-mach-3
#[tokio::test]
async fn a_hand_comes_back_after_the_host_restarts_with_growing_waits() {
    let timing = Timing {
        beat: Duration::from_millis(100),
        dead: Duration::from_millis(400),
        backoff_start: Duration::from_millis(50),
        backoff_max: Duration::from_millis(400),
    };
    let c = connected("call-restart", timing, || vec![echo()]).await;
    let port: u16 = c.rig.addr.rsplit(':').next().unwrap().parse().unwrap();
    let db = c.rig.db.clone();
    // the host goes away; something answers the port and hangs up, so the tries can be counted
    let (certs, machine) = (c.certs.clone(), c.machine);
    c.rig.shut();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .unwrap();
    let mut gaps = Vec::new();
    let mut last = Instant::now();
    let until = Instant::now() + Duration::from_millis(1200);
    while Instant::now() < until {
        if let Ok(Ok((s, _))) =
            tokio::time::timeout(Duration::from_millis(300), listener.accept()).await
        {
            gaps.push(last.elapsed());
            last = Instant::now();
            drop(s);
        }
    }
    drop(listener);
    assert!(gaps.len() >= 3, "{gaps:?}");
    assert!(gaps[2] > gaps[0], "waits did not grow: {gaps:?}");
    assert!(
        gaps.iter().all(|g| *g < Duration::from_millis(800)),
        "{gaps:?}"
    );
    // the host is back: the hand is online again within the longest wait
    let back = rig_on(db, &certs, timing, port).await;
    let began = Instant::now();
    while !back.hub.is_online(machine) {
        assert!(
            began.elapsed() < Duration::from_secs(3),
            "the hand did not come back"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

// INV-job-1
#[tokio::test]
async fn remote_background_job_events_are_forwarded_to_host_with_remapped_started_seq() {
    let bg = Fake::tool("bg_job", |_args, ctx| {
        Box::pin(async move {
            let mut started = anybot_store::NewEvent::new(
                "job.started",
                "bot",
                json!({"id": 42, "command": "tts.py", "interactive": false}).to_string(),
            );
            started.bot_id = Some(ctx.bot_id);
            started.thread_id = Some(ctx.thread_id);
            let hand_seq = ctx.db.append(started).await.unwrap();
            let (db, bot, thread) = (ctx.db.clone(), ctx.bot_id, ctx.thread_id);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(80)).await;
                let mut ended = anybot_store::NewEvent::new(
                    "job.ended",
                    "bot",
                    json!({
                        "id": 42,
                        "command": "tts.py",
                        "exit": 0,
                        "secs": 12,
                        "by": null,
                        "started_seq": hand_seq,
                        "tail": "rendered voice.wav"
                    })
                    .to_string(),
                );
                ended.bot_id = Some(bot);
                ended.thread_id = Some(thread);
                let _ = db.append(ended).await;
            });
            ToolOutput::ok("moved to background")
        })
    });
    let c = connected("call-remote-jobs", Timing::default(), || vec![bg]).await;
    let out = call(&c, "bg_job", json!({}), "c1").await;
    assert!(!out.is_error, "{}", out.text);

    // By the time call() returns, job.started must already be in the host DB.
    let started = c
        .rig
        .db
        .thread_events_of_kind(c.thread, "job.started", 0, u64::MAX)
        .await
        .unwrap();
    assert_eq!(started.len(), 1, "expected host job.started immediately");
    let host_started_seq = started[0].seq;

    // Wait for job.ended to arrive from the hand.
    let mut ended = Vec::new();
    for _ in 0..40 {
        ended = c
            .rig
            .db
            .thread_events_of_kind(c.thread, "job.ended", 0, u64::MAX)
            .await
            .unwrap();
        if !ended.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(ended.len(), 1, "host never received remote job.ended");
    let body: serde_json::Value = serde_json::from_str(&ended[0].data.body).unwrap();
    assert_eq!(
        body["started_seq"].as_u64(),
        Some(host_started_seq),
        "started_seq must be remapped to the host's job.started seq"
    );
    assert_eq!(body["tail"].as_str(), Some("rendered voice.wav"));
}

/// A tool that remembers which turns it was told are over.
struct Hears(Arc<std::sync::Mutex<Vec<(i64, i64, i64)>>>);

impl Tool for Hears {
    fn name(&self) -> &str {
        "hears"
    }
    fn description(&self) -> &str {
        "a test tool"
    }
    fn schema(&self) -> serde_json::Value {
        json!({"type": "object", "properties": {}})
    }
    fn run(&self, _: serde_json::Value, _: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async { ToolOutput::ok("") })
    }
    fn turn_ended(&self, bot: i64, thread: i64, turn: i64) -> BoxFuture<'_, ()> {
        if let Ok(mut heard) = self.0.lock() {
            heard.push((bot, thread, turn));
        }
        Box::pin(async {})
    }
}

// INV-screen-11
#[tokio::test]
async fn a_hands_tools_are_told_that_a_turn_is_over() {
    let heard = Arc::default();
    let tool: Arc<dyn Tool> = Arc::new(Hears(Arc::clone(&heard)));
    let c = connected("call-turn-ended", Timing::default(), || vec![tool]).await;
    let over = Msg::TurnEnded {
        bot_id: 1,
        thread_id: 2,
        turn_id: 3,
    };
    assert!(c.rig.hub.send_to(c.machine, over).await);
    for _ in 0..500 {
        if !heard.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(*heard.lock().unwrap(), [(1, 2, 3)]);
}
