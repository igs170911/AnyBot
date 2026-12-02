//! 「Always allow」 kept narrow, end to end (#294): what the card offers, what
//! the saved rule then lets through, and what it still asks.

use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::watch;

use super::*;
use anybot_tools::test_support::{Setup, setup};

/// A call, and the stop switch that must stay alive while it waits.
fn call(s: &Setup, id: &str, command: &str) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        tool: "shell".into(),
        category: None,
        args: json!({ "command": command }),
        stop,
    };
    (c, tx)
}

/// The card `gate.asked` shows for call `id`, once it is open.
async fn card(g: &PermissionGate, s: &Setup, id: &str) -> Value {
    for _ in 0..300 {
        let open = g.inner.pending.lock().unwrap().keys().any(|k| k.2 == id);
        let events = s.db.read_since(0, 1000).await.unwrap();
        let found = events
            .into_iter()
            .filter(|e| e.data.kind == "gate.asked")
            .map(|e| serde_json::from_str::<Value>(&e.data.body).unwrap())
            .find(|b| b["id"] == id);
        if let (true, Some(b)) = (open, found) {
            return b;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let all: Vec<String> =
        s.db.read_since(0, 1000)
            .await
            .unwrap()
            .into_iter()
            .map(|e| format!("{} {}", e.data.kind, e.data.body))
            .collect();
    panic!("no card for {id}: {all:#?}");
}

/// Ask about `command`, answer the card with `choice` (saving its drafts), and return the card.
async fn ask_and_answer(
    g: &PermissionGate,
    s: &Setup,
    id: &str,
    command: &str,
    choice: Choice,
) -> Value {
    let (c, _tx) = call(s, id, command);
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    let shown = card(g, s, id).await;
    let edits: Vec<(String, String, String, String)> = shown["drafts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            let f = |k: &str| d[k].as_str().unwrap().to_owned();
            (f("category"), f("action"), f("target"), f("machine"))
        })
        .collect();
    let edits = if choice == Choice::AllowAlways {
        edits
    } else {
        Vec::new()
    };
    g.answer(s.thread, 1, id, choice, &edits).unwrap();
    w.await.unwrap();
    shown
}

/// Whether `command` is allowed at once, without a card.
async fn allowed_at_once(g: &PermissionGate, s: &Setup, id: &str, command: &str) -> bool {
    let (c, _tx) = call(s, id, command);
    let v = tokio::time::timeout(Duration::from_millis(500), g.check(&c)).await;
    matches!(v, Ok(Verdict::Allow(_)))
}

// FR-gate-14
#[tokio::test]
async fn always_allow_for_a_delete_saves_the_whole_line_and_only_that() {
    let s = setup("narrow-rm", 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into());
    let shown = ask_and_answer(&g, &s, "c1", "rm -rf build", Choice::AllowAlways).await;
    assert_eq!(shown["allow_always"], true);
    assert_eq!(shown["drafts"][0]["target"], "rm -rf build");
    assert!(allowed_at_once(&g, &s, "c2", "rm -rf build").await);
    assert!(!allowed_at_once(&g, &s, "c3", "rm -rf build ~/Documents").await);
    assert!(!allowed_at_once(&g, &s, "c4", "rm -rf dist").await);
}

#[tokio::test]
async fn always_allow_for_an_ordinary_command_stays_a_prefix() {
    let s = setup("narrow-make", 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into());
    let shown = ask_and_answer(&g, &s, "c1", "make test", Choice::AllowAlways).await;
    assert_eq!(shown["allow_always"], true);
    assert!(allowed_at_once(&g, &s, "c2", "make test -j4").await);
}

// FR-gate-14
#[tokio::test]
async fn always_allow_is_not_offered_where_its_rule_would_not_stop_the_next_card() {
    let s = setup("narrow-hide", 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into());
    // the template asks about every delete: an allow rule cannot beat it
    let shown = ask_and_answer(&g, &s, "c1", "rm ./old.txt", Choice::DenyOnce).await;
    assert_eq!(shown["allow_always"], false);
    // a word with a space cannot be a rule of the whole line
    let shown = ask_and_answer(&g, &s, "c2", "git push origin 'a b'", Choice::DenyOnce).await;
    assert_eq!(shown["allow_always"], false);
    // what cannot be followed is asked whatever the rules say
    let shown = ask_and_answer(&g, &s, "c3", "rg --pre ./x foo", Choice::DenyOnce).await;
    assert_eq!(shown["allow_always"], false);
    // 「ask about everything」 asks anyway
    let target = anybot_store::Target::Bot(s.bot);
    s.db.set_setting("bot.permission_mode", target, "ask_all".into(), "t")
        .await
        .unwrap();
    let shown = ask_and_answer(&g, &s, "c4", "make", Choice::DenyOnce).await;
    assert_eq!(shown["allow_always"], false);
}
