//! A command begins its own turn. With a state-machine test of the rule that a command begins its own turn (docs/INVARIANTS.md, INV-turn-5): plain
//! messages and commands, queued or at once, at random moments, into the real agent on a scripted model.

use std::time::Duration;

use anybot_provider::{Request, Role};
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::SendMode;
use crate::goal::mode::{Mode, mode_of};
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use crate::test_support::{Step, setup, wait_idle};

fn failed(e: &impl ToString) -> TestCaseError {
    TestCaseError::fail(e.to_string())
}

fn text(kind: u8, n: usize) -> String {
    match kind {
        0 => "/goal clear".to_owned(),
        1 => format!("/plan p{n}"),
        2 => "放棄計畫".to_owned(),
        _ => format!("m{n}"),
    }
}

/// A command sent while the Bot works begins a turn of its own, however it is sent.
#[tokio::test]
async fn a_command_sent_while_the_bot_works_begins_its_own_turn() {
    let rule = |r: &Request| {
        let user = all_text(r, Role::User);
        if user.contains("/plan") {
            Reply::text("計畫如上。")
        } else if results_in(r) < 40 {
            Reply::calls(&[("w1", "look", json!({}))])
        } else {
            Reply::text("看完了。")
        }
    };
    let look = Probe::slow("look", Duration::from_millis(20));
    let l = lp("plan-while-working", vec![look], None, rule).await;
    l.say("c1", "慢慢看").await;
    l.wait("tool.finished", 1).await;
    l.agent
        .send(
            l.thread,
            "c2".into(),
            "/plan 官網改版".into(),
            SendMode::Now,
        )
        .await
        .unwrap();
    // a plain message behind it waits for the plan's turn: it does not take the command's place
    l.say("c3", "順便看標題").await;
    l.wait("turn.ended", 3).await;
    let users = l.bodies("chat.user").await;
    let texts: Vec<_> = users.iter().map(|b| b["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["慢慢看", "/plan 官網改版", "順便看標題"]);
    assert!(users[1]["interjected"].is_null(), "not read as a remark");
    let ends = l.bodies("turn.ended").await;
    assert_eq!(ends[0]["reason"], "stopped");
}

proptest! {
    // INV-turn-5
    #[test]
    fn a_command_is_always_the_message_its_turn_starts_from(
        sends in prop::collection::vec((0u8..6, any::<bool>(), 0u64..15), 1..6),
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| failed(&e))?;
        rt.block_on(async {
            let s = setup("inv-commands", 1).await;
            s.fake.script(1, vec![Step::Text("ok"), Step::Wait(Duration::from_millis(8)), Step::Done]);
            let mut want = Vec::new();
            for (n, (kind, now, gap)) in sends.iter().enumerate() {
                let mode = if *now { SendMode::Now } else { SendMode::Queue };
                want.push(text(*kind, n));
                s.agent.send(s.thread, format!("c{n}"), text(*kind, n), mode).await.map_err(|e| failed(&e))?;
                tokio::time::sleep(Duration::from_millis(*gap)).await;
            }
            wait_idle(&s).await;
            let events = s.db.thread_history(s.thread).await.map_err(|e| failed(&e))?;
            let steps: Vec<_> = events
                .iter()
                .filter(|e| matches!(e.data.kind.as_str(), "chat.user" | "turn.started"))
                .collect();
            let mut read = Vec::new();
            for (i, e) in steps.iter().enumerate().filter(|(_, e)| e.data.kind == "chat.user") {
                let body: Value = serde_json::from_str(&e.data.body).map_err(|e| failed(&e))?;
                let said = body["text"].as_str().unwrap_or_default().to_owned();
                if mode_of(&said, false) != Mode::Plain {
                    let next = steps.get(i + 1).map(|e| e.data.kind.as_str());
                    prop_assert_eq!(next, Some("turn.started"), "{} was not the message of its turn", said);
                    prop_assert!(body["interjected"].is_null());
                }
                read.push(said);
            }
            // each message is read once, commands too
            read.sort();
            want.sort();
            prop_assert_eq!(read, want);
            Ok(())
        })?;
    }
}
