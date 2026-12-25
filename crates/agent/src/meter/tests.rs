//! Tests that every call to a model is on the usage page exactly once: the services here say (10, 5) for each
//! answer, also for one that fails, so the page has to show that times the requests they saw.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anybot_provider::{ErrorKind, Event, Request, Role};
use serde_json::{Value, json};

use super::Meter;
use crate::SendMode;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{
    Probe, Reply, Scripted, all_text, is_aside, is_summary, is_verify, results_in,
};
use crate::test_support::{Step, setup, temp_db, wait_for};

/// The reply, with (10, 5) said just before its end.
fn billed(mut r: Reply) -> Reply {
    r.events.retain(|e| !matches!(e, Event::Usage { .. }));
    let end = r.events.len().saturating_sub(1);
    let used = Event::Usage {
        input: 10,
        output: 5,
        cache_read: 0,
        cache_write: 0,
    };
    r.events.insert(end, used);
    r
}

/// `(calls, input, output)` of the usage page.
async fn page(db: &anybot_store::Db) -> (i64, i64, i64) {
    let r = db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
    r.days.iter().fold((0, 0, 0), |t, d| {
        (t.0 + d.calls, t.1 + d.input, t.2 + d.output)
    })
}

/// Wait for what still runs in the background, then compare the page with the requests.
async fn each_request_counts_once(l: &L) {
    let want = || {
        let n = i64::try_from(l.gw.requests().len()).unwrap();
        (n, n * 10, n * 5)
    };
    for _ in 0..200 {
        if page(&l.db).await == want() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(page(&l.db).await, want());
    l.db.rebuild_derived().await.unwrap();
    assert_eq!(page(&l.db).await, want(), "worked out from the events");
}

async fn purposes(l: &L, purpose: &str) -> usize {
    let calls = l.bodies("model.call").await;
    calls.iter().filter(|b| b["purpose"] == purpose).count()
}

#[tokio::test]
async fn one_call_gives_its_words_and_calls_or_why_it_failed_or_took_too_long() {
    let slow = Duration::from_secs(60);
    for (i, want) in [None, Some("other"), Some("temporary")].iter().enumerate() {
        let gw = Scripted::new(move |_: &Request| match i {
            0 => Reply::calls(&[("v1", "read_file", json!({ "path": "a" }))]).with_text("看"),
            1 => Reply::fail(ErrorKind::Other),
            _ => Reply::text("太慢").after(slow),
        });
        let db = temp_db(&format!("meter-one-{i}"));
        let meter = Meter::new(db.clone(), gw, "background", None);
        let wait = (i == 2).then_some(Duration::from_millis(20));
        let got = meter.ask(1, Request::ask("m", "x"), wait).await;
        assert_eq!(got.failed.as_ref().map(|e| e.kind.name()), *want);
        assert_eq!(page(&db).await.0, 1, "a call that failed is a call");
        if want.is_none() {
            assert_eq!(got.calls[0].name, "read_file");
            assert_eq!(got.words().unwrap(), "看");
        }
    }
}

// INV-usage-4
#[tokio::test]
async fn a_title_is_counted_for_the_bot_and_not_for_the_task() {
    for (name, end) in [("ok", Step::Done), ("bad", Step::Fail(ErrorKind::Other))] {
        let s = setup(&format!("meter-title-{name}"), 1).await;
        s.fake
            .script(1, vec![Step::Text("好"), Step::Usage(100, 7), Step::Done]);
        s.fake
            .title_script(vec![Step::Text("煮拉麵"), Step::Usage(40, 4), end]);
        s.agent
            .send(s.thread, "a".into(), "怎麼煮？".into(), SendMode::Queue)
            .await
            .unwrap();
        wait_for(&s.db, s.thread, "thread.titled", 1).await;
        assert_eq!(page(&s.db).await, (2, 140, 11), "{name}");
        s.db.rebuild_derived().await.unwrap();
        assert_eq!(page(&s.db).await, (2, 140, 11), "{name}");
        let calls =
            s.db.thread_events_of_kind(s.thread, "model.call", 0, u64::MAX)
                .await
                .unwrap();
        assert_eq!(calls.len(), 1, "the title is no part of the conversation");
    }
}

// INV-usage-4
#[tokio::test]
async fn the_analysis_of_being_stuck_is_counted_with_the_one_that_brought_nothing() {
    for none_first in [false, true] {
        let rule = move |r: &Request| {
            billed(match is_aside(r) {
                true if none_first && !r.tools.is_empty() => Reply::text("我再看一次"),
                true => Reply::text(r#"{"summary":"一直失敗","methods":["換方法"],"need":"路徑"}"#),
                false => Reply::calls(&[("c", "look", json!({ "same": true }))]),
            })
        };
        let name = format!("meter-stuck-{none_first}");
        let l = lp(&name, vec![Probe::ok("look")], None, rule).await;
        l.say("c1", "做").await;
        l.wait("loop.paused", 1).await;
        each_request_counts_once(&l).await;
        assert_eq!(purposes(&l, "stuck").await, 1 + usize::from(none_first));
        l.agent.stop(l.thread);
        l.wait("turn.ended", 1).await;
        let n = l.gw.steps().len() + 1 + usize::from(none_first);
        assert_eq!(l.ended().await["usage"]["input"], n * 10);
    }
}

/// Writes a goal and ticks it, then says it is done; the check looks once, then passes it (or fails).
fn goal(r: &Request, check: Reply) -> Reply {
    let notes = |t: &str| json!({ "notes": format!("- [{t}] 目標：簡介改好\n- [ ] 驗收：有截圖") });
    match (is_verify(r), results_in(r)) {
        (true, 0) => Reply::calls(&[("v", "read_file", json!({ "path": "a" }))]),
        (true, _) => check,
        (_, 0) => Reply::calls(&[("n0", "work_notes", notes(" "))]),
        (_, 1) => Reply::calls(&[("n1", "work_notes", notes("x"))]),
        _ => Reply::text("改好了"),
    }
}

// INV-usage-4
#[tokio::test]
async fn every_call_of_the_check_of_a_goal_is_counted() {
    let pass = Reply::text(r#"{"passed":true,"gaps":[],"blocking":"none"}"#);
    for (name, check) in [("pass", pass), ("fail", Reply::fail(ErrorKind::Other))] {
        let tools = anybot_tools::builtin_tools()
            .into_iter()
            .filter(|t| t.name() == "work_notes")
            .chain([Probe::ok("read_file") as _])
            .collect();
        let rule = move |r: &Request| billed(goal(r, check.clone()));
        let l = lp(&format!("meter-verify-{name}"), tools, None, rule).await;
        l.say("c1", "/goal 簡介改好").await;
        l.wait("goal.verdict", 1).await;
        l.agent.stop(l.thread);
        l.wait("turn.ended", 1).await;
        l.idle().await;
        let checks = l.gw.requests().iter().filter(|r| is_verify(r)).count();
        assert!(checks >= 2);
        assert_eq!(purposes(&l, "verify").await, checks);
        each_request_counts_once(&l).await;
    }
}

// INV-usage-4
#[tokio::test]
async fn a_summary_in_the_background_is_counted_whether_it_is_used_or_not() {
    for (name, summary) in [
        ("used", Reply::summary("目標：整理")),
        ("short", Reply::text("太短")),
    ] {
        let steps = AtomicUsize::new(0);
        let rule = move |r: &Request| {
            if is_summary(r) {
                return billed(summary.clone());
            }
            let k = steps.fetch_add(1, Ordering::SeqCst);
            billed(match k {
                0..8 => {
                    Reply::calls(&[("c", "look", json!({ "n": k }))]).with_text(&"字".repeat(600))
                }
                _ => Reply::text("做完了"),
            })
        };
        let l = lp(
            &format!("meter-summary-{name}"),
            vec![Probe::counted("look")],
            None,
            rule,
        )
        .await;
        l.tune(|t| (t.window, t.keep) = (6600, 2));
        l.say("c1", "做").await;
        l.wait("turn.ended", 1).await;
        l.wait("thread.titled", 1).await;
        each_request_counts_once(&l).await;
        let asked = l.gw.requests().iter().filter(|r| is_summary(r)).count();
        assert!(asked >= 1);
        assert_eq!(purposes(&l, "summary").await, asked);
    }
}

/// Three finished turns, each with a question of `chars` characters, and the thread's name.
async fn talked(name: &str, chars: usize, rule: fn(&Request) -> Reply) -> L {
    let l = lp(name, vec![], None, rule).await;
    l.tune(|t| (t.window, t.keep) = (10_000_000, 2));
    for i in 0..3 {
        let ask = format!("{i}{}", "字".repeat(chars));
        l.say(&format!("c{i}"), &ask).await;
        l.wait("turn.ended", i + 1).await;
        l.idle().await;
    }
    l.wait("thread.titled", 1).await;
    l
}

// INV-usage-4
#[tokio::test]
async fn a_summary_asked_for_by_hand_is_counted_whether_it_is_kept_or_not() {
    let kept = |r: &Request| {
        billed(match is_summary(r) {
            true => Reply::summary("目標：整理"),
            false => Reply::text("好的"),
        })
    };
    let l = talked("meter-hand", 200, kept).await;
    l.agent.summarize_now(l.thread).await.unwrap();
    each_request_counts_once(&l).await;

    let blank = |r: &Request| {
        billed(match is_summary(r) {
            true => Reply::text(" \n "),
            false => Reply::text("好的"),
        })
    };
    let l = talked("meter-hand-blank", 200, blank).await;
    assert!(l.agent.summarize_now(l.thread).await.is_err());
    each_request_counts_once(&l).await;
}

// INV-usage-4: one part of a long conversation failing does not hide what the other parts cost.
#[tokio::test]
async fn a_long_summary_that_fails_halfway_still_counts_every_part() {
    let rule = |r: &Request| {
        if !is_summary(r) {
            return billed(Reply::text("好的"));
        }
        if all_text(r, Role::User).contains("】0字") {
            return billed(Reply::fail(ErrorKind::Other));
        }
        billed(Reply::summary("一段")).after(Duration::from_millis(80))
    };
    let l = talked("meter-parts", 30_000, rule).await;
    assert!(l.agent.summarize_now(l.thread).await.is_err());
    let parts = l.gw.requests().iter().filter(|r| is_summary(r)).count();
    assert!(parts >= 2, "{parts}");
    each_request_counts_once(&l).await;
    let last: Value = json!(l.bodies("context.summary").await);
    assert_eq!(last, json!([]));
}
