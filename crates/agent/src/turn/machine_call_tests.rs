//! Which machine a call runs on: the conversation's current one, or the one the model names (FR-mach-11, FR-mach-12).

use std::sync::{Arc, Mutex};

use anybot_provider::Request;
use anybot_tools::{BoxFuture, Machines, ToolContext, ToolOutput, Toolbox};
use serde_json::{Value, json};

use crate::SendMode;
use crate::test_support::scripted::{Probe, Reply, Scripted, results_in};
use crate::test_support::{build, wait_for};

/// Hands that only write down what they were asked.
#[derive(Default)]
struct Hands {
    seen: Mutex<Vec<(i64, String, Value)>>,
}

impl Machines for Hands {
    fn remote(&self, tool: &str) -> bool {
        tool == "act" || tool == "computer"
    }

    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        args: Value,
        _ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        self.seen
            .lock()
            .unwrap()
            .push((machine, tool.to_owned(), args));
        Box::pin(async { ToolOutput::ok("on the hand") })
    }
}

struct Rig {
    db: anybot_store::Db,
    agent: crate::Agent,
    thread: i64,
    count: Arc<Probe>,
    hands: Arc<Hands>,
}

async fn rig(name: &str, args: Value) -> Rig {
    rig_of(name, "act", args).await
}

async fn rig_of(name: &str, tool: &'static str, args: Value) -> Rig {
    let args2 = args.clone();
    let rule = move |r: &Request| {
        if results_in(r) == 0 {
            Reply::calls(&[("c1", tool, args2.clone())])
        } else {
            Reply::text("好")
        }
    };
    let gw = Scripted::new(rule);
    let count = Probe::ok(tool);
    let hands = Arc::new(Hands::default());
    let mut tb = Toolbox::empty()
        .with_gate(Arc::new(anybot_tools::test_support::AllowAll))
        .with_machines(hands.clone());
    tb.register(count.clone());
    let (db, agent, _bot, thread) = build(name, 1, gw, tb).await;
    Rig {
        db,
        agent,
        thread,
        count,
        hands,
    }
}

impl Rig {
    async fn turn(&self, id: &str) {
        self.agent
            .send(self.thread, id.into(), "做".into(), SendMode::Queue)
            .await
            .unwrap();
        wait_for(&self.db, self.thread, "turn.ended", 1).await;
    }

    async fn result(&self) -> String {
        let bodies = self.db.thread_history(self.thread).await.unwrap();
        bodies
            .iter()
            .filter(|e| e.data.kind == "tool.finished")
            .map(|e| e.data.body.clone())
            .next_back()
            .unwrap_or_default()
    }
}

// FR-mach-11
#[tokio::test]
async fn a_call_runs_on_the_host_until_the_conversation_is_switched() {
    let r = rig("mc-host", json!({"x": 1})).await;
    r.turn("t1").await;
    assert_eq!(r.count.count(), 1);
    assert!(r.hands.seen.lock().unwrap().is_empty());
}

// FR-mach-11
#[tokio::test]
async fn after_a_switch_the_call_goes_to_the_hand_with_its_number_in_the_arguments() {
    let r = rig("mc-hand", json!({"x": 1})).await;
    let nas =
        r.db.add_machine(
            "nas".into(),
            "h".into(),
            String::new(),
            "{}".into(),
            "1".into(),
        )
        .await
        .unwrap();
    r.db.set_thread_machine(r.thread, Some(nas)).await.unwrap();
    r.turn("t1").await;
    assert_eq!(r.count.count(), 0);
    let seen = r.hands.seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        vec![(
            nas,
            "act".to_owned(),
            json!({"x": 1, "machine": nas.to_string()})
        )]
    );
    assert!(r.result().await.contains("on the hand"));
    let calls = r.db.thread_history(r.thread).await.unwrap();
    let shown = calls.iter().find(|e| e.data.kind == "tool.call").unwrap();
    assert!(
        shown.data.body.contains("\"machine\""),
        "{}",
        shown.data.body
    );
}

// FR-mach-12
#[tokio::test]
async fn a_machine_the_model_names_is_found_by_alias_and_an_unknown_one_fails() {
    let r = rig("mc-alias", json!({"machine": "家裡那台"})).await;
    let nas =
        r.db.add_machine(
            "nas".into(),
            "h".into(),
            String::new(),
            "{}".into(),
            "1".into(),
        )
        .await
        .unwrap();
    r.db.rename_machine(nas, "nas".into(), "家裡那台".into())
        .await
        .unwrap();
    r.turn("t1").await;
    let seen = r.hands.seen.lock().unwrap().clone();
    assert_eq!(seen.first().map(|s| s.0), Some(nas));
    let r2 = rig("mc-unknown", json!({"machine": "nowhere"})).await;
    r2.turn("t1").await;
    assert_eq!(r2.count.count(), 0);
    assert!(r2.hands.seen.lock().unwrap().is_empty());
    assert!(
        r2.result().await.contains("nowhere"),
        "{}",
        r2.result().await
    );
}

// FR-mach-12
#[tokio::test]
async fn a_screen_call_that_names_a_machine_goes_to_that_hand_and_naming_the_host_keeps_it_here() {
    let args = json!({"action": "screenshot", "machine": "nas"});
    let r = rig_of("mc-screen-hand", "computer", args).await;
    let nas =
        r.db.add_machine(
            "nas".into(),
            "h".into(),
            String::new(),
            "{}".into(),
            "1".into(),
        )
        .await
        .unwrap();
    r.turn("t1").await;
    assert_eq!(r.count.count(), 0, "nothing reached the host's screen");
    let seen = r.hands.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].0, seen[0].1.as_str()), (nas, "computer"));

    let here = rig_of(
        "mc-screen-host",
        "computer",
        json!({"action": "screenshot", "machine": "host"}),
    )
    .await;
    here.turn("t1").await;
    assert_eq!(here.count.count(), 1, "the host's own screen was used");
    assert!(here.hands.seen.lock().unwrap().is_empty());
}
