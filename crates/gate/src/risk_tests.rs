//! End-to-end risk tier enforcement and logging at the permission gate (R-C, INV-risk-3).

use std::time::Duration;

use anybot_store::NewGateRule;
use anybot_tools::test_support::{Setup, setup};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::{Choice, PermissionGate};
use anybot_tools::{Gate, GateCall, Verdict};

fn call(s: &Setup, id: &str, tool: &str, args: Value) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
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

async fn gate_for(name: &str) -> (PermissionGate, Setup) {
    let s = setup(name, 1).await;
    (PermissionGate::new(s.db.clone(), "/h/u".into()), s)
}

async fn events_of(s: &Setup, kind: &str) -> Vec<Value> {
    s.db.read_since(0, 1000)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.data.kind == kind)
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

/// The `gate.asked` card for `id`, once its event is stored (the card exists only as that event).
async fn wait_asked(s: &Setup, id: &str) -> Value {
    for _ in 0..500 {
        if let Some(card) = events_of(s, "gate.asked")
            .await
            .into_iter()
            .find(|b| b["id"] == id)
        {
            return card;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no gate.asked event for {id}");
}

// INV-risk-3
#[tokio::test]
async fn explicit_allow_rule_for_r2_command_allows_and_logs_risk_r2() {
    let (g, s) = gate_for("risk-r2-rule-allow").await;
    s.db.gate_add_rule(
        s.bot,
        NewGateRule {
            category: "command".into(),
            action: "run".into(),
            target: "echo".into(),
            machine: "*".into(),
            result: "allow".into(),
            note: "allow echo".into(),
            enabled: true,
            hook: Default::default(),
        },
    )
    .await
    .unwrap();
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "echo hi"}));
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    let decided = events_of(&s, "gate.decided").await;
    assert_eq!(decided[0]["result"], "allow");
    assert_eq!(decided[0]["risk"], "R2");
}

// INV-risk-3
#[tokio::test]
async fn unruled_r2_command_asks_and_logs_risk_r2_on_card_and_decision() {
    let (g, s) = gate_for("risk-r2-unruled-ask").await;
    let (c, _tx) = call(&s, "c1", "shell", json!({"command": "make build"}));
    let g2 = g.clone();
    let wait = tokio::spawn(async move { g2.check(&c).await });
    let asked = wait_asked(&s, "c1").await;
    assert_eq!(asked["risk"], "R2");
    assert!(g.answer(s.thread, 1, "c1", Choice::AllowOnce, &[]).unwrap());
    assert!(matches!(wait.await.unwrap(), Verdict::Allow(_)));
    let decided = events_of(&s, "gate.decided").await;
    assert_eq!(decided[0]["result"], "allow");
    assert_eq!(decided[0]["risk"], "R2");
}

// INV-risk-3
#[tokio::test]
async fn read_allowed_logs_r0_and_protected_block_logs_r3() {
    let (g, s) = gate_for("risk-r0-r3").await;
    let (read_call, _tx) = call(&s, "c-read", "read_file", json!({"path": "/h/u/notes.txt"}));
    s.db.gate_add_rule(
        s.bot,
        NewGateRule {
            category: "file".into(),
            action: "read".into(),
            target: "/h/u/**".into(),
            machine: "*".into(),
            result: "allow".into(),
            note: "read home".into(),
            enabled: true,
            hook: Default::default(),
        },
    )
    .await
    .unwrap();
    assert!(matches!(g.check(&read_call).await, Verdict::Allow(_)));

    let (own_call, _tx2) = call(
        &s,
        "c-own",
        "edit_file",
        json!({"path": "/h/u/.ssh/authorized_keys"}),
    );
    assert!(matches!(g.check(&own_call).await, Verdict::Deny(_)));

    let decided = events_of(&s, "gate.decided").await;
    let read_ev = decided.iter().find(|e| e["id"] == "c-read").unwrap();
    let own_ev = decided.iter().find(|e| e["id"] == "c-own").unwrap();
    assert_eq!(read_ev["risk"], "R0");
    assert_eq!(own_ev["risk"], "R3");
}
