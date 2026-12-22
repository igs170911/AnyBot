//! Tests of the gate end to end: the waiting, the buttons, rule growth,
//! hiding, the log (FR-gate-2, 12–16, 22).

use std::sync::Arc;
use std::time::Duration;

use anybot_store::{NewGateRule, Target};
use serde_json::json;
use tokio::sync::watch;

use super::*;
use anybot_tools::Closed;
use anybot_tools::test_support::setup;

fn call(
    bot: i64,
    thread: i64,
    id: &str,
    tool: &str,
    args: serde_json::Value,
) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: bot,
        thread_id: thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        tool: tool.into(),
        category: None,
        args,
        stop,
    };
    (c, tx)
}

async fn gate_for(name: &str) -> (PermissionGate, anybot_tools::test_support::Setup) {
    let s = setup(name, 1).await;
    let home = std::path::PathBuf::from("/h/u");
    (PermissionGate::new(s.db.clone(), home), s)
}

async fn kinds(s: &anybot_tools::test_support::Setup, kind: &str) -> Vec<serde_json::Value> {
    let events = s.db.read_since(0, 1000).await.unwrap();
    events
        .into_iter()
        .filter(|e| e.data.kind == kind)
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

/// The `gate.asked` events, waiting until at least one is stored: the card
/// opens in memory a moment before its event is written.
pub(crate) async fn asked(s: &anybot_tools::test_support::Setup) -> Vec<serde_json::Value> {
    for _ in 0..200 {
        let found = kinds(s, "gate.asked").await;
        if !found.is_empty() {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no gate.asked event");
}

/// Wait until a card for `id` is open.
async fn card_open(g: &PermissionGate, id: &str) {
    for _ in 0..200 {
        if g.inner.pending.lock().unwrap().keys().any(|k| k.2 == id) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no card for {id}");
}

// FR-gate-22
#[tokio::test]
async fn a_call_the_rules_allow_gets_a_permit_and_a_log_entry() {
    let (g, s) = gate_for("gate-allow").await;
    let (c, _tx) = call(s.bot, s.thread, "c1", "now", json!({}));
    let Verdict::Allow(p) = g.check(&c).await else {
        panic!("not allowed");
    };
    assert!(
        g.permits()
            .verify(p.token(), "now", &json!({}), now_ms())
            .is_ok()
    );
    let log = kinds(&s, "gate.decided").await;
    assert_eq!(
        (log[0]["result"].as_str(), log[0]["mode"].as_str()),
        (Some("allow"), Some("rules"))
    );
}

#[tokio::test]
async fn a_block_rule_denies_with_its_reason_and_counts_a_hit() {
    let (g, s) = gate_for("gate-block").await;
    let (c, _tx) = call(
        s.bot,
        s.thread,
        "c1",
        "shell",
        json!({"command": "cat ~/.ssh/id_rsa"}),
    );
    let Verdict::Deny(why) = g.check(&c).await else {
        panic!("not denied");
    };
    assert!(why.contains("blocked") && why.contains(".ssh"), "{why}");
    let rules = s.db.gate_rules(s.bot).await.unwrap();
    assert!(rules.iter().any(|r| r.target == "~/.ssh/**" && r.hits == 1));
    assert!(kinds(&s, "gate.asked").await.is_empty());
}

// FR-gate-2
#[tokio::test]
async fn the_mode_changes_the_next_call_at_once() {
    let (g, s) = gate_for("gate-mode").await;
    let t = Target::Bot(s.bot);
    let ssh = json!({"command": "cat ~/.ssh/id_rsa"});
    s.db.set_setting("bot.permission_mode", t.clone(), "allow_all".into(), "t")
        .await
        .unwrap();
    let (c, _tx) = call(s.bot, s.thread, "c1", "shell", ssh.clone());
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    s.db.set_setting("bot.permission_mode", t, "ask_all".into(), "t")
        .await
        .unwrap();
    let (c, _tx) = call(s.bot, s.thread, "c2", "shell", ssh);
    assert!(
        matches!(g.check(&c).await, Verdict::Deny(_)),
        "block rules still block"
    );
}

#[tokio::test]
async fn a_call_nobody_covers_waits_for_allow_once() {
    let (g, s) = gate_for("gate-once").await;
    let (c, _tx) = call(
        s.bot,
        s.thread,
        "c1",
        "shell",
        json!({"command": "make test"}),
    );
    let g2 = g.clone();
    let waiting = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    let asked = asked(&s).await;
    assert_eq!(asked[0]["why"], "no_rule");
    assert_eq!(asked[0]["shown"], "make test");
    assert_eq!(asked[0]["machine"], "host");
    assert_eq!(asked[0]["drafts"][0]["target"], "make test");
    assert!(g.answer(s.thread, 1, "c1", Choice::AllowOnce, &[]).unwrap());
    assert!(matches!(waiting.await.unwrap(), Verdict::Allow(_)));
    let n = s.db.gate_rules(s.bot).await.unwrap().len();
    // allowing once grows nothing, and the card is gone
    assert_eq!(s.db.gate_rules(s.bot).await.unwrap().len(), n);
    assert!(!g.answer(s.thread, 1, "c1", Choice::AllowOnce, &[]).unwrap());
    assert_eq!(kinds(&s, "gate.answered").await[0]["choice"], "allow_once");
}

#[tokio::test]
async fn allow_always_grows_the_edited_rule_and_it_applies_next_time() {
    let (g, s) = gate_for("gate-always").await;
    let (c, _tx) = call(
        s.bot,
        s.thread,
        "c1",
        "shell",
        json!({"command": "make test"}),
    );
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    let edit = (
        "command".to_owned(),
        "run".to_owned(),
        "make".to_owned(),
        "*".to_owned(),
    );
    assert!(
        g.answer(s.thread, 1, "c1", Choice::AllowAlways, &[edit])
            .unwrap()
    );
    assert!(matches!(w.await.unwrap(), Verdict::Allow(_)));
    let (c, _tx) = call(
        s.bot,
        s.thread,
        "c2",
        "shell",
        json!({"command": "make build"}),
    );
    assert!(
        matches!(g.check(&c).await, Verdict::Allow(_)),
        "no card this time"
    );
    assert_eq!(asked(&s).await.len(), 1);
}

#[tokio::test]
async fn a_bad_edited_rule_is_refused_and_the_card_stays() {
    let (g, s) = gate_for("gate-badedit").await;
    let (c, _tx) = call(s.bot, s.thread, "c1", "shell", json!({"command": "make"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    let bad = (
        "command".to_owned(),
        "run".to_owned(),
        " ".to_owned(),
        "*".to_owned(),
    );
    assert_eq!(
        g.answer(s.thread, 1, "c1", Choice::AllowAlways, &[bad]),
        Err("bad_target")
    );
    assert!(g.answer(s.thread, 1, "c1", Choice::DenyOnce, &[]).unwrap());
    assert!(matches!(w.await.unwrap(), Verdict::Deny(_)));
}

// FR-gate-16
#[tokio::test]
async fn a_refusal_blocks_the_same_call_for_the_rest_of_the_turn() {
    let (g, s) = gate_for("gate-refuse").await;
    let args = json!({"command": "make"});
    let (c, _tx) = call(s.bot, s.thread, "c1", "shell", args.clone());
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    g.answer(s.thread, 1, "c1", Choice::DenyOnce, &[]).unwrap();
    assert!(matches!(w.await.unwrap(), Verdict::Deny(_)));
    // the same call again: no new card
    let (again, _tx2) = call(s.bot, s.thread, "c2", "shell", args.clone());
    assert!(matches!(g.check(&again).await, Verdict::Deny(_)));
    assert_eq!(asked(&s).await.len(), 1);
    // a message in another thread changes nothing; one in this thread, even an
    // interjection in the same turn, means the same call is asked again (FR-gate-16)
    g.user_spoke(s.thread + 100);
    assert!(matches!(g.check(&again).await, Verdict::Deny(_)));
    g.user_spoke(s.thread);
    let (spoke, _tx4) = call(s.bot, s.thread, "c4", "shell", args.clone());
    let g4 = g.clone();
    let w = tokio::spawn(async move { g4.check(&spoke).await });
    card_open(&g, "c4").await;
    g.answer(s.thread, 1, "c4", Choice::AllowOnce, &[]).unwrap();
    assert!(matches!(w.await.unwrap(), Verdict::Allow(_)));
    // another turn asks again
    let (mut other, _tx3) = call(s.bot, s.thread, "c3", "shell", args);
    other.turn_id = 2;
    let g3 = g.clone();
    let w = tokio::spawn(async move { g3.check(&other).await });
    card_open(&g, "c3").await;
    g.answer(s.thread, 2, "c3", Choice::AllowOnce, &[]).unwrap();
    assert!(matches!(w.await.unwrap(), Verdict::Allow(_)));
}

#[tokio::test]
async fn deny_always_grows_a_block_rule() {
    let (g, s) = gate_for("gate-denyalways").await;
    let (c, _tx) = call(s.bot, s.thread, "c1", "shell", json!({"command": "make"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    let edit = (
        "command".to_owned(),
        "run".to_owned(),
        "make".to_owned(),
        "*".to_owned(),
    );
    g.answer(s.thread, 1, "c1", Choice::DenyAlways, &[edit])
        .unwrap();
    assert!(matches!(w.await.unwrap(), Verdict::Deny(_)));
    let (c, _tx) = call(
        s.bot,
        s.thread,
        "c2",
        "shell",
        json!({"command": "make other"}),
    );
    assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
}

// FR-gate-15
#[tokio::test]
async fn an_unanswered_card_times_out_as_a_refusal() {
    let (g, s) = gate_for("gate-timeout").await;
    let g = g.with_timeout(Duration::from_millis(50));
    let (c, _tx) = call(s.bot, s.thread, "c1", "shell", json!({"command": "make"}));
    assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
    assert_eq!(kinds(&s, "gate.answered").await[0]["choice"], "timeout");
    assert!(g.inner.pending.lock().unwrap().is_empty());
}

#[tokio::test]
async fn stop_ends_the_wait() {
    let (g, s) = gate_for("gate-stop").await;
    let (c, tx) = call(s.bot, s.thread, "c1", "shell", json!({"command": "make"}));
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    tx.send_replace(true);
    assert!(matches!(w.await.unwrap(), Verdict::Deny(_)));
    assert!(g.inner.pending.lock().unwrap().is_empty());
    assert_eq!(kinds(&s, "gate.answered").await[0]["choice"], "stopped");
}

#[tokio::test]
async fn an_unreadable_command_asks_and_offers_no_rule() {
    let (g, s) = gate_for("gate-unreadable").await;
    let (c, _tx) = call(
        s.bot,
        s.thread,
        "c1",
        "shell",
        json!({"command": "bash run.sh"}),
    );
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    let asked = asked(&s).await;
    assert_eq!(
        (asked[0]["why"].as_str(), asked[0]["unreadable"].as_str()),
        (Some("unreadable"), Some("shell"))
    );
    assert!(asked[0]["drafts"].as_array().unwrap().is_empty());
    g.answer(s.thread, 1, "c1", Choice::DenyOnce, &[]).unwrap();
    w.await.unwrap();
}

// FR-loop-2
#[tokio::test]
async fn a_tool_with_a_block_everything_rule_is_hidden() {
    let (g, s) = gate_for("gate-hides").await;
    g.refresh(s.bot).await;
    assert!(!g.hides(s.bot, "shell"));
    let rule = NewGateRule {
        category: "command".into(),
        action: "run".into(),
        target: "*".into(),
        machine: "*".into(),
        result: "block".into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    };
    s.db.gate_add_rule(s.bot, rule).await.unwrap();
    g.refresh(s.bot).await;
    assert!(g.hides(s.bot, "shell"));
    assert!(!g.hides(s.bot, "read_file"));
    // 「allow all」 hides nothing
    s.db.set_setting(
        "bot.permission_mode",
        Target::Bot(s.bot),
        "allow_all".into(),
        "t",
    )
    .await
    .unwrap();
    g.refresh(s.bot).await;
    assert!(!g.hides(s.bot, "shell"));
    let gate: Arc<dyn Gate> = Arc::new(g);
    assert!(!gate.hides(999, "shell"));
}

// FR-gate-18
#[tokio::test]
async fn the_sandbox_list_comes_from_the_block_rules() {
    let (g, s) = gate_for("gate-sandbox").await;
    g.refresh(s.bot).await;
    let r = g.closed(s.bot);
    assert!(r.deny_read.contains(&"/h/u/.ssh/**".to_owned()));
    assert!(r.deny_write.contains(&"/h/u/.ssh/**".to_owned()));
    s.db.set_setting(
        "bot.permission_mode",
        Target::Bot(s.bot),
        "allow_all".into(),
        "t",
    )
    .await
    .unwrap();
    let own = format!("{}/**", anybot_tools::paths::data_dir(&s.db).display());
    g.refresh(s.bot).await;
    let open = g.closed(s.bot);
    assert_eq!(
        (open.deny_read, open.deny_write),
        (vec![own.clone()], vec![own])
    );
}

// FR-chat-9
#[tokio::test]
async fn attachments_are_checked_against_attachment_rules() {
    let (g, s) = gate_for("gate-attach").await;
    assert!(g.attachment_blocked(s.bot, "id_rsa").await.is_some());
    assert!(g.attachment_blocked(s.bot, "KEY.pem").await.is_some());
    assert!(g.attachment_blocked(s.bot, "notes.txt").await.is_none());
}

// FR-gate-21, NFR-gate-5
#[tokio::test]
async fn try_it_names_the_rule_that_decides() {
    let (g, s) = gate_for("gate-try").await;
    let input = TryInput {
        category: "command".into(),
        action: String::new(),
        text: "cat ~/.ssh/id_rsa".into(),
    };
    let j = g.try_input(s.bot, &input).await.unwrap();
    assert_eq!(j.outcome, Outcome::Block);
    let id = j.rule.unwrap();
    let rule =
        s.db.gate_rules(s.bot)
            .await
            .unwrap()
            .into_iter()
            .find(|r| r.id == id)
            .unwrap();
    assert_eq!(rule.target, "~/.ssh/**");
}

// FR-gate-21
#[tokio::test]
async fn try_it_judges_every_kind_of_input() {
    let (g, s) = gate_for("gate-try2").await;
    let input = |category: &str, action: &str, text: &str| TryInput {
        category: category.into(),
        action: action.into(),
        text: text.into(),
    };
    let out = |j: Judgement| (j.outcome, j.why);
    let j = g
        .try_input(s.bot, &input("file", "read", "~/.aws/credentials"))
        .await
        .unwrap();
    assert_eq!(out(j), (Outcome::Block, Why::Rule));
    let j = g
        .try_input(s.bot, &input("file", "delete", "/tmp/x"))
        .await
        .unwrap();
    assert_eq!(j.outcome, Outcome::Ask);
    let j = g
        .try_input(
            s.bot,
            &input("browser", "click", "https://a.com text:Buy now"),
        )
        .await
        .unwrap();
    assert_eq!(j.outcome, Outcome::Ask);
    let j = g
        .try_input(s.bot, &input("browser", "open", "https://a.com"))
        .await
        .unwrap();
    assert_eq!(j.outcome, Outcome::Allow);
    let j = g
        .try_input(s.bot, &input("attachment", "", "my.key"))
        .await
        .unwrap();
    assert_eq!(j.outcome, Outcome::Block);
    let j = g
        .try_input(s.bot, &input("screen", "operate", "Terminal"))
        .await
        .unwrap();
    assert_eq!(j.outcome, Outcome::Ask);
    s.db.set_setting(
        "bot.permission_mode",
        Target::Bot(s.bot),
        "ask_all".into(),
        "t",
    )
    .await
    .unwrap();
    let j = g
        .try_input(s.bot, &input("browser", "open", "https://a.com"))
        .await
        .unwrap();
    assert_eq!(out(j), (Outcome::Ask, Why::AskAll));
}

#[tokio::test]
async fn a_refusal_in_one_thread_does_not_reach_another_with_the_same_turn_number() {
    let (g, s) = gate_for("gate-threads").await;
    let args = json!({"command": "make"});
    let (c, _tx) = call(s.bot, s.thread, "c1", "shell", args.clone());
    let g2 = g.clone();
    let w = tokio::spawn(async move { g2.check(&c).await });
    card_open(&g, "c1").await;
    g.answer(s.thread, 1, "c1", Choice::DenyOnce, &[]).unwrap();
    w.await.unwrap();
    // another thread: turn 1, the same call id and arguments
    let (c, _tx) = call(s.bot, s.thread + 1, "c1", "shell", args);
    let g3 = g.clone();
    let w = tokio::spawn(async move { g3.check(&c).await });
    card_open(&g, "c1").await;
    assert!(
        g.answer(s.thread + 1, 1, "c1", Choice::AllowOnce, &[])
            .unwrap()
    );
    assert!(matches!(w.await.unwrap(), Verdict::Allow(_)));
}
