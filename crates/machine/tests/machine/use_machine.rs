//! `use_machine`: the Bot switches machines in the chat, with a card when it may not use the machine yet (FR-mach-12).

use std::sync::Arc;
use std::time::Duration;

use anybot_machine::{Timing, UseMachine};
use anybot_store::{HOST_ID, machine_ref};
use anybot_tools::{Questions, Tool, ToolOutput};
use serde_json::json;

use super::support::{Connected, connected, ok};

fn nothing() -> Vec<Arc<dyn Tool>> {
    Vec::new()
}

struct Rig {
    c: Connected,
    questions: Questions,
    tool: Arc<UseMachine>,
}

async fn rig(name: &str) -> Rig {
    let c = connected(name, Timing::default(), nothing).await;
    let questions = Questions::default();
    let tool = Arc::new(UseMachine::new(questions.clone(), c.rig.hub.clone()));
    Rig { c, questions, tool }
}

impl Rig {
    async fn run(&self, machine: &str, id: &str) -> ToolOutput {
        let (ctx, _stop) = self.c.ctx(id);
        self.tool.run(json!({ "machine": machine }), ctx).await
    }

    async fn current(&self) -> i64 {
        ok(
            self.c
                .rig
                .db
                .machine_of_thread(self.c.thread, self.c.bot)
                .await,
            "the current machine",
        )
    }

    /// Answer the card the tool put up, once it is there.
    async fn answer(&self, text: &str) {
        for _ in 0..100 {
            let cards = ok(
                self.c
                    .rig
                    .db
                    .thread_events_of_kind(self.c.thread, "loop.paused", 0, u64::MAX)
                    .await,
                "the cards",
            );
            if !cards.is_empty() && self.questions.answer(self.c.thread, text.to_owned()) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        unreachable!("no card to answer");
    }
}

// FR-mach-12
#[tokio::test]
async fn a_machine_outside_the_list_asks_and_once_or_add_both_switch() {
    let r = rig("use-card").await;
    assert_eq!(r.current().await, HOST_ID);
    // 「這次」: switched, not on the list
    let ask = r.run("NAS", "u1");
    let choice = anybot_core::coded("machine_once", &[]);
    let (out, ()) = tokio::join!(ask, r.answer(&choice));
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(r.current().await, r.c.machine);
    assert!(r.c.rig.db.bot_machines(r.c.bot).await.unwrap().is_empty());
    let cards =
        r.c.rig
            .db
            .thread_events_of_kind(r.c.thread, "loop.paused", 0, u64::MAX)
            .await
            .unwrap();
    assert!(
        cards[0].data.body.contains("machine_may_use"),
        "{}",
        cards[0].data.body
    );
    // the line in the chat, coded so the page can say it in any language
    let notes =
        r.c.rig
            .db
            .thread_events_of_kind(r.c.thread, "chat.notice", 0, u64::MAX)
            .await
            .unwrap();
    assert!(
        notes[0].data.body.contains("machine_switched"),
        "{}",
        notes[0].data.body
    );
    // back to the host: no card
    let back = r.run("host", "u2").await;
    assert!(!back.is_error, "{}", back.text);
    assert_eq!(r.current().await, HOST_ID);
    // 「加進清單」: switched and on the list; the next time no card
    let ask = r.run("nas", "u3");
    let choice = anybot_core::coded("machine_add", &[]);
    let (out, ()) = tokio::join!(ask, r.answer(&choice));
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(
        r.c.rig.db.bot_machines(r.c.bot).await.unwrap(),
        vec![r.c.machine]
    );
    assert!(!r.run("host", "u4").await.is_error);
    let again = r.run(&machine_ref(r.c.machine), "u5").await;
    assert!(!again.is_error, "{}", again.text);
    assert_eq!(r.current().await, r.c.machine);
}

// FR-mach-12
#[tokio::test]
async fn saying_no_to_the_card_leaves_the_conversation_where_it_was() {
    let r = rig("use-no").await;
    let ask = r.run("nas", "u1");
    let choice = anybot_core::coded("machine_no", &[]);
    let (out, ()) = tokio::join!(ask, r.answer(&choice));
    assert!(out.is_error, "{}", out.text);
    assert_eq!(r.current().await, HOST_ID);
    assert!(r.c.rig.db.bot_machines(r.c.bot).await.unwrap().is_empty());
}

// FR-mach-12, FR-mach-14
#[tokio::test]
async fn a_name_that_does_not_exist_and_a_hand_that_is_offline_are_said_plainly() {
    let r = rig("use-names").await;
    let none = r.run("nowhere", "u1").await;
    assert!(
        none.is_error && none.text.contains("nowhere") && none.text.contains("nas"),
        "{}",
        none.text
    );
    let same = r.run("host", "u2").await;
    assert!(
        !same.is_error && same.text.contains("已經"),
        "{}",
        same.text
    );
    r.c.rig
        .db
        .rename_machine(r.c.machine, "nas".into(), "家裡那台".into())
        .await
        .unwrap();
    let _ = r.c.stop.send(true);
    for _ in 0..100 {
        if !r.c.rig.hub.is_online(r.c.machine) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let offline = r.run("家裡那台", "u3").await;
    assert!(
        offline.is_error && offline.text.contains("離線"),
        "{}",
        offline.text
    );
    assert_eq!(r.current().await, HOST_ID);
}

// FR-mach-12
#[tokio::test]
async fn the_model_is_told_to_name_the_machine() {
    let r = rig("use-words").await;
    assert_eq!(r.tool.name(), "use_machine");
    assert!(!r.tool.description().is_empty());
    let schema = r.tool.schema();
    assert_eq!(schema["required"], json!(["machine"]));
    assert_eq!(schema["properties"]["machine"]["type"], "string");
}

// FR-mach-7
#[tokio::test]
async fn whoever_watches_the_machines_hears_that_one_changed() {
    let r = rig("use-changed").await;
    let hub = &r.c.rig.hub;
    assert_eq!(hub.timing().beat, Timing::default().beat);
    let mut changes = hub.changes();
    assert!(hub.changed(7));
    assert_eq!(changes.recv().await.ok(), Some(7));
}

// NFR-mach-3: what holds keys and rules says only its name in a log
#[tokio::test]
async fn nothing_that_holds_a_key_shows_it_in_a_log() {
    let r = rig("use-debug").await;
    let own = super::support::dir("use-debug-hand");
    let rules = anybot_machine::HandRules::new(&own, own.join("home"));
    let shown = format!(
        "{:?} {:?} {rules:?}",
        r.c.rig.hub,
        anybot_machine::Asker::default()
    );
    assert_eq!(shown, "Hub Asker HandRules");
}

// NFR-mach-2: a host that showed nothing is signed by nobody
#[test]
fn a_host_without_a_certificate_is_not_trusted() {
    assert!(!anybot_machine::pin::signed_by(&[], "not a certificate"));
}
