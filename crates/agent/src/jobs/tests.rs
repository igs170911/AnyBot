//! Tests of the background-command notices (#292).

use std::sync::atomic::Ordering;

use anybot_store::Event;
use serde_json::{Value, json};

use super::{has_auto_wake_job, notice, unended};
use crate::test_support::ev;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_provider::{Request, Role};

fn at(seq: u64, at_ms: i64, kind: &str, body: &Value) -> Event {
    Event {
        seq,
        at_ms,
        data: ev(1, None, kind, body),
    }
}

fn started(seq: u64, id: u64, cmd: &str) -> Event {
    at(
        seq,
        100,
        "job.started",
        &json!({ "id": id, "command": cmd }),
    )
}

fn ended(seq: u64, of: u64, id: u64, by: Option<&str>) -> Event {
    let b =
        json!({ "id": id, "command": "make", "exit": 0, "secs": 120, "by": by, "started_seq": of });
    at(seq, 200, "job.ended", &b)
}

#[test]
fn an_ended_command_is_told_once_with_the_ones_still_running() {
    let mut events = vec![
        started(1, 1, "make"),
        started(2, 2, "npm run dev"),
        ended(3, 1, 1, None),
    ];
    let n = notice(&events, 0).unwrap();
    assert!(
        n.text
            .contains("背景指令 #1 結束（exit 0，花了 2 分鐘）：make"),
        "{}",
        n.text
    );
    assert!(n.text.contains("還在跑的背景指令：#2 npm run dev"));
    assert_eq!((n.seqs, n.ended), (vec![3], vec![(1, 0)]));
    events.push(at(
        4,
        300,
        "loop.hint",
        &json!({ "text": "…", "jobs": [3] }),
    ));
    assert!(notice(&events, 0).is_none(), "told once");
}

#[test]
fn who_stopped_it_decides_what_is_said() {
    let events = vec![started(1, 1, "make"), ended(2, 1, 1, Some("user"))];
    let n = notice(&events, 0).unwrap();
    assert!(n.text.contains("使用者停掉的，不要再開"));
    assert!(n.ended.is_empty(), "nothing to wake the Bot for");
    let events = vec![started(1, 1, "make"), ended(2, 1, 1, Some("bot"))];
    assert!(notice(&events, 0).is_none(), "the Bot stopped it itself");
}

#[test]
fn commands_of_an_earlier_run_of_anybot_are_not_running() {
    let mut new = started(2, 2, "new");
    new.at_ms = 200;
    let events = vec![started(1, 1, "old"), new];
    assert_eq!(unended(&events, 150, true), vec![(1, "old".to_owned())]);
    assert_eq!(unended(&events, 150, false), vec![(2, "new".to_owned())]);
    assert_eq!(unended(&events, 50, false).len(), 2);
}

// INV-job-1
#[test]
fn interactive_terminals_do_not_count_as_auto_wake_jobs() {
    let pty = at(
        1,
        100,
        "job.started",
        &json!({ "id": 1, "command": "ssh gpu", "interactive": true }),
    );
    let pipe = at(
        2,
        100,
        "job.started",
        &json!({ "id": 2, "command": "ssh gpu 'python gen.py'", "interactive": false }),
    );
    assert!(!has_auto_wake_job(std::slice::from_ref(&pty), 0));
    assert!(has_auto_wake_job(&[pty, pipe], 0));
}

#[test]
fn a_job_ended_tail_is_carried_into_the_notice() {
    let events = vec![
        started(1, 1, "ssh gpu 'python gen.py'"),
        at(
            2,
            200,
            "job.ended",
            &json!({
                "id": 1,
                "command": "ssh gpu 'python gen.py'",
                "exit": 0,
                "secs": 95,
                "by": null,
                "started_seq": 1,
                "tail": "saved /tmp/voice.wav",
            }),
        ),
    ];
    let n = notice(&events, 0).unwrap();
    assert!(
        n.text.contains("最後輸出：\nsaved /tmp/voice.wav"),
        "{}",
        n.text
    );
}

/// Write what the files tools write for background command `id`.
async fn job_ends(l: &L, id: u64) {
    let mut s = ev(
        l.thread,
        None,
        "job.started",
        &json!({ "id": id, "command": "make", "interactive": false }),
    );
    s.bot_id = Some(l.bot);
    let seq = l.db.append(s).await.unwrap();
    let b = json!({
        "id": id,
        "command": "make",
        "exit": 0,
        "secs": 3,
        "by": null,
        "started_seq": seq,
        "tail": "built target/out.wav",
    });
    let mut e = ev(l.thread, None, "job.ended", &b);
    e.bot_id = Some(l.bot);
    l.db.append(e).await.unwrap();
}

// INV-job-1
#[tokio::test]
async fn an_idle_bot_is_woken_when_its_background_command_ends() {
    let rule = |r: &Request| {
        let user = all_text(r, Role::User);
        if user.contains("再來") {
            Reply::text("又好了")
        } else if user.contains("背景指令 #1 結束")
            && user.contains("built target/out.wav")
            && user.contains("背景指令已經結束")
        {
            Reply::text("make 做完了")
        } else {
            Reply::text("好")
        }
    };
    let l = lp("jobs-wake", Vec::new(), None, rule).await;
    l.say("c1", "跑 make").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    job_ends(&l, 1).await;
    l.wait("turn.ended", 2).await;
    let done = l.bodies("text.done").await;
    assert_eq!(done[1]["text"], "make 做完了");
    let notes = l.bodies("chat.notice").await;
    assert!(
        notes[0]["text"]
            .as_str()
            .unwrap()
            .contains("job_ended_wake")
    );
    next_turn_is_the_next_question(&l, 2).await;
}

#[tokio::test]
async fn a_working_bot_hears_of_it_after_its_next_tool_results() {
    let rule = |r: &Request| match results_in(r) {
        _ if all_text(r, Role::User).contains("再來") => Reply::text("又好了"),
        0 => Reply::calls(&[("x1", "slow", json!({}))]),
        _ => Reply::text("好"),
    };
    // the tool works until the background command has ended
    let ended = Probe::ok("ended");
    let slow = Probe::after("slow", &ended);
    let l = lp("jobs-busy", vec![slow], None, rule).await;
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    job_ends(&l, 1).await;
    ended.runs.fetch_add(1, Ordering::SeqCst);
    l.wait("turn.ended", 1).await;
    let second = l.gw.steps()[1].clone();
    assert!(all_text(&second, Role::User).contains("背景指令 #1 結束"));
    next_turn_is_the_next_question(&l, 1).await;
}

/// After `turns` turns the Bot is not woken again: what it says next answers the next question (「再來」).
async fn next_turn_is_the_next_question(l: &L, turns: usize) {
    l.idle().await;
    l.say("c9", "再來").await;
    l.wait("turn.ended", turns + 1).await;
    l.idle().await;
    let done = l.bodies("text.done").await;
    assert_eq!(done.len(), turns + 1, "no turn of its own: {done:?}");
    assert_eq!(done[turns]["text"], "又好了");
}

#[tokio::test]
async fn a_summary_puts_back_the_commands_still_running() {
    let l = lp("jobs-state", Vec::new(), None, |_: &Request| {
        Reply::text("好")
    })
    .await;
    assert_eq!(l.agent.live_state(l.thread).await.unwrap(), None);
    let mut s = ev(
        l.thread,
        None,
        "job.started",
        &json!({ "id": 4, "command": "npm run dev" }),
    );
    s.bot_id = Some(l.bot);
    l.db.append(s).await.unwrap();
    let state = l.agent.live_state(l.thread).await.unwrap().unwrap();
    assert!(state.contains("#4 npm run dev"));
    // the summary message carries it
    let events = vec![
        at(1, 0, "chat.user", &json!({ "text": "舊" })),
        at(2, 0, "chat.user", &json!({ "text": "新" })),
        at(
            3,
            0,
            "context.summary",
            &json!({ "text": "目標：…", "keep_from_seq": 2, "state": state }),
        ),
    ];
    let m = crate::build_messages("", &events);
    let text = m[1].text_joined();
    assert!(
        text.contains("【整理時的現況】") && text.contains("npm run dev"),
        "{text}"
    );
}
