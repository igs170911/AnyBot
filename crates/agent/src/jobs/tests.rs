//! Tests of the background-command notices (#292).

use std::time::Duration;

use std::sync::atomic::Ordering;

use anybot_store::Event;
use serde_json::{Value, json};

use super::{Runs, has_auto_wake_job, notice, running};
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

/// This run of AnyBot, begun at `born_ms`, with no hands.
fn here(born_ms: i64) -> Runs {
    Runs {
        born_ms,
        machines: Vec::new(),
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
    let n = notice(&events, &here(0)).unwrap();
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
    assert!(notice(&events, &here(0)).is_none(), "told once");
}

#[test]
fn who_stopped_it_decides_what_is_said() {
    let events = vec![started(1, 1, "make"), ended(2, 1, 1, Some("user"))];
    let n = notice(&events, &here(0)).unwrap();
    assert!(n.text.contains("使用者停掉的，不要再開"));
    assert!(n.ended.is_empty(), "nothing to wake the Bot for");
    let events = vec![started(1, 1, "make"), ended(2, 1, 1, Some("bot"))];
    assert!(
        notice(&events, &here(0)).is_none(),
        "the Bot stopped it itself"
    );
}

#[test]
fn commands_of_an_earlier_run_of_anybot_are_not_running() {
    let mut new = started(2, 2, "new");
    new.at_ms = 200;
    let events = vec![started(1, 1, "old"), new];
    assert_eq!(running(&events, &here(150)), vec![(2, "new".to_owned())]);
    assert_eq!(running(&events, &here(50)).len(), 2);
}

// INV-job-2
#[test]
fn a_command_of_a_hand_runs_on_through_a_restart_here_until_the_machine_is_gone() {
    let b = json!({ "id": 1, "command": "render", "machine": 3, "hand_seq": 9 });
    let events = vec![at(1, 100, "job.started", &b)];
    let mut runs = here(150);
    assert!(running(&events, &runs).is_empty());
    runs.machines = vec![1, 3];
    assert_eq!(running(&events, &runs), vec![(1, "render".to_owned())]);
    assert!(has_auto_wake_job(&events, &runs));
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
    assert!(!has_auto_wake_job(std::slice::from_ref(&pty), &here(0)));
    assert!(has_auto_wake_job(&[pty, pipe], &here(0)));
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
    let n = notice(&events, &here(0)).unwrap();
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

/// A background command of the thread that ended with the program that ran it.
async fn job_is_lost(l: &L, id: u64) {
    let b = json!({ "id": id, "command": "render", "interactive": false });
    let mut s = ev(l.thread, None, "job.started", &b);
    s.bot_id = Some(l.bot);
    l.db.append(s).await.unwrap();
    let open = l.db.unended_jobs(i64::MAX).await.unwrap();
    l.db.end_lost_job(&open[0]).await.unwrap();
}

// INV-job-2
#[tokio::test]
async fn a_bot_whose_command_was_lost_with_its_hand_is_told_it_was_not_finished() {
    let rule = |r: &Request| {
        let user = all_text(r, Role::User);
        Reply::text(if user.contains("背景指令 #1 沒有做完") {
            "它沒做完"
        } else {
            "好"
        })
    };
    let l = lp("jobs-lost", Vec::new(), None, rule).await;
    l.say("c1", "算圖，好了跟我說").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    job_is_lost(&l, 1).await;
    l.wait("turn.ended", 2).await;
    assert_eq!(l.bodies("text.done").await[1]["text"], "它沒做完");
    // a command that is lost every time is not begun again for ever
    for n in 2..5 {
        l.idle().await;
        job_is_lost(&l, n).await;
        l.wait("loop.hint", usize::try_from(n).unwrap()).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        l.bodies("turn.ended").await.len(),
        3,
        "woken twice, then told only"
    );
}

// INV-job-2
#[tokio::test]
async fn going_on_after_a_restart_leaves_the_commands_of_a_hand_running() {
    let l = lp("jobs-remote", Vec::new(), None, |_: &Request| {
        Reply::text("好")
    })
    .await;
    let caps = "{}".to_owned();
    let added =
        l.db.add_machine("nas".into(), "k".into(), "f".into(), caps, "1".into());
    let hand = added.await.unwrap();
    for body in [
        json!({ "id": 1, "command": "render", "machine": hand, "hand_seq": 5 }),
        json!({ "id": 2, "command": "make" }),
    ] {
        let mut e = ev(l.thread, None, "job.started", &body);
        e.bot_id = Some(l.bot);
        l.db.append(e).await.unwrap();
    }
    l.db.append(ev(l.thread, Some(1), "turn.started", &json!({})))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let tools = anybot_tools::Toolbox::empty();
    let again = crate::Agent::with_toolbox(l.db.clone(), l.gw.clone(), tools);
    again.resume(l.thread).await.unwrap();
    l.wait("turn.ended", 2).await;
    let ended = l.bodies("job.ended").await;
    assert_eq!(ended.len(), 1);
    assert_eq!(
        (&ended[0]["id"], &ended[0]["by"]),
        (&json!(2), &json!("restart"))
    );
    let state = again.live_state(l.thread).await.unwrap().unwrap();
    assert!(state.contains("#1 render"), "{state}");
}
