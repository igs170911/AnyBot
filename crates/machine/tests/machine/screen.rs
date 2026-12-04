//! The screen tool on a hand: the host's gate is asked about each action, the picture comes over, and what must be covered is covered before it leaves the hand (FR-scr-10, NFR-scr-4).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_machine::{RemoteGate, Timing};
use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, PermitCheck, Verdict};
use serde_json::{Value, json};

use super::support::{Answers, Connected, connected_asking};

/// The host's gate: remembers what it was asked, refuses what `deny` names.
#[derive(Default)]
struct Host {
    asked: Mutex<Vec<GateCall>>,
    deny: Mutex<Option<String>>,
}

impl Gate for Host {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            self.asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(call.clone());
            match self
                .deny
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
            {
                Some(why) => Verdict::Deny(why),
                None => Verdict::Allow(Permit::unchecked()),
            }
        })
    }
}

async fn with_screen(name: &str) -> (Connected, FakeScreen, Arc<Host>) {
    let fake = FakeScreen::demo();
    let host = Arc::new(Host::default());
    let fills: Arc<dyn anybot_tools::Fills> = Arc::new(anybot_tools::NoFills);
    let answers: Answers = (host.clone(), fills);
    let backend = fake.clone();
    let c = connected_asking(
        name,
        Timing::default(),
        Some(answers),
        move |check: Arc<dyn PermitCheck>, asker, _rules| {
            let screen = Screen::new(Arc::new(backend), Arc::new(RemoteGate::new(asker)))
                .with_settle(Duration::ZERO);
            screen.tools(&check)
        },
    )
    .await;
    (c, fake, host)
}

async fn run(c: &Connected, args: Value, id: &str) -> anybot_tools::ToolOutput {
    let (ctx, _stop) = c.ctx(id);
    c.rig.hub.call(c.machine, "computer", args, ctx).await
}

// FR-scr-10
#[tokio::test]
async fn the_hosts_gate_is_asked_with_the_machine_the_program_and_the_button() {
    let (c, fake, host) = with_screen("screen-ask").await;
    let shot = run(&c, json!({"action": "screenshot"}), "c1").await;
    assert!(!shot.is_error, "{}", shot.text);
    let out = run(&c, json!({"action": "click", "name": "Open files"}), "c2").await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(fake.acts().len(), 1);
    let asked = host.asked.lock().unwrap_or_else(PoisonError::into_inner);
    let last = &asked[asked.len() - 1];
    assert_eq!(last.tool, "computer");
    assert_eq!(last.args["app"], "calc");
    assert_eq!(last.args["text"], "Open files");
    assert_eq!(last.args["judged"], true);
    assert_eq!(last.args["machine"], anybot_store::machine_ref(c.machine));
}

// FR-scr-10
#[tokio::test]
async fn what_the_host_refuses_is_not_done_on_the_hand() {
    let (c, fake, host) = with_screen("screen-deny").await;
    *host.deny.lock().unwrap_or_else(PoisonError::into_inner) = Some("不准".into());
    run(&c, json!({"action": "screenshot"}), "c1").await;
    let out = run(&c, json!({"action": "click", "x": 40, "y": 80}), "c2").await;
    assert!(out.is_error && out.text.contains("不准"), "{}", out.text);
    assert!(fake.acts().is_empty());
}

// NFR-scr-4
#[tokio::test]
async fn the_picture_comes_to_the_host_with_the_card_number_already_covered() {
    let (c, fake, _host) = with_screen("screen-cover").await;
    fake.show("card");
    let out = run(&c, json!({"action": "screenshot"}), "c1").await;
    assert!(!out.is_error, "{}", out.text);
    assert!(!out.text.contains("4111"), "{}", out.text);
    // the file is in the host's own files, marked as from the hand
    let id = out
        .detail
        .as_ref()
        .and_then(|d| d["file"]["id"].as_str())
        .unwrap_or_default()
        .to_owned();
    let row = c.rig.db.get_file(&id).await.ok().flatten();
    let row = row.unwrap_or_else(|| unreachable!("the picture did not arrive"));
    assert_eq!(row.machine, anybot_store::machine_ref(c.machine));
    assert!(std::fs::metadata(c.rig.db.file_path(&row)).is_ok_and(|m| m.len() > 0));
}

#[tokio::test]
async fn a_screen_that_is_not_ready_on_the_hand_tells_the_host_why() {
    let (c, fake, _host) = with_screen("screen-notready").await;
    fake.set_status(anybot_screen::Status::NotReady(
        anybot_screen::NotReady::new("no_driver"),
    ));
    let out = run(&c, json!({"action": "screenshot"}), "c1").await;
    assert!(
        out.is_error && out.text.contains("還沒準備好"),
        "{}",
        out.text
    );
}
