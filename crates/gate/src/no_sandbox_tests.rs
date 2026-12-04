//! 「這台沒有沙盒」 (FR-gate-19): without a sandbox every command is asked in
//! 「rules」 mode, and what the sandbox reads comes from the judged rules.

use anybot_store::Target;
use serde_json::json;
use tokio::sync::watch;

use super::*;
use anybot_tools::Closed;
use anybot_tools::test_support::setup;

fn input(category: &str, text: &str) -> TryInput {
    TryInput {
        category: category.into(),
        action: String::new(),
        text: text.into(),
    }
}

async fn gate(name: &str, sandbox: bool) -> (PermissionGate, anybot_tools::test_support::Setup) {
    let s = setup(name, 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into()).with_sandbox_support(sandbox);
    (g, s)
}

#[tokio::test]
async fn with_a_sandbox_a_known_safe_command_goes_through() {
    let (g, s) = gate("nosb-yes", true).await;
    let j = g.try_input(s.bot, &input("command", "ls")).await.unwrap();
    assert_eq!(j.outcome, Outcome::Allow);
    assert!(!g.sandbox_missing());
}

// FR-gate-19
#[tokio::test]
async fn without_a_sandbox_every_command_is_asked_in_rules_mode() {
    let (g, s) = gate("nosb-no", false).await;
    assert!(g.sandbox_missing());
    let j = g.try_input(s.bot, &input("command", "ls")).await.unwrap();
    assert_eq!((j.outcome, j.why), (Outcome::Ask, Why::NoSandbox));
    assert_eq!(j.why.code(), "no_sandbox");
    // a block rule still blocks
    let j = g
        .try_input(s.bot, &input("command", "sudo ls"))
        .await
        .unwrap();
    assert_eq!(j.outcome, Outcome::Block);
    // only commands: reading a file is not asked
    let j = g.try_input(s.bot, &input("file", "/tmp/x")).await.unwrap();
    assert_ne!(j.why, Why::NoSandbox);
    // and a real call waits at a card (nobody answers: the gate's wait is cut short)
    let g = g.with_timeout(Duration::from_millis(50));
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: "c1".into(),
        tool: "shell".into(),
        category: None,
        args: json!({"command": "ls"}),
        stop,
    };
    assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
    drop(tx);
    let asked = s.db.read_since(0, 100).await.unwrap();
    assert!(asked.iter().any(|e| e.data.kind == "gate.asked"));
}

// FR-gate-19
#[tokio::test]
async fn the_other_modes_do_not_change() {
    let (g, s) = gate("nosb-modes", false).await;
    s.db.set_setting(
        "bot.permission_mode",
        Target::Bot(s.bot),
        "allow_all".into(),
        "t",
    )
    .await
    .unwrap();
    let j = g.try_input(s.bot, &input("command", "ls")).await.unwrap();
    assert_eq!((j.outcome, j.why), (Outcome::Allow, Why::AllowAll));
}

#[tokio::test]
async fn the_sandbox_reads_the_rules_of_the_last_judged_call() {
    let (g, s) = gate("nosb-closed", true).await;
    let own = format!("{}/**", anybot_tools::paths::data_dir(&s.db).display());
    // before any call is judged: AnyBot's own folder, never nothing
    assert_eq!(g.closed(s.bot).deny_read, std::slice::from_ref(&own));
    assert_eq!(g.closed(s.bot).deny_write, std::slice::from_ref(&own));
    g.refresh(s.bot).await;
    let r = g.closed(s.bot);
    assert!(r.deny_read.contains(&"/h/u/.ssh/**".to_owned()));
    assert!(
        g.names(s.bot)
            .contains(&("~/.ssh/**".to_owned(), "/h/u/.ssh/**".to_owned()))
    );
    s.db.set_setting(
        "bot.permission_mode",
        Target::Bot(s.bot),
        "allow_all".into(),
        "t",
    )
    .await
    .unwrap();
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: "c2".into(),
        tool: "shell".into(),
        category: None,
        args: json!({"command": "ls"}),
        stop,
    };
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    drop(tx);
    assert_eq!(
        g.closed(s.bot).deny_read,
        [own],
        "allow all closes only AnyBot's own folder"
    );
}

// FR-gate-19, FR-mach-13
#[tokio::test]
async fn a_command_on_another_machine_is_asked_even_where_the_host_has_a_sandbox() {
    let (g, s) = gate("nosb-hand", true).await;
    let g = g.with_timeout(Duration::from_millis(50));
    let call = |machine: serde_json::Value, id: &str| {
        let (_tx, stop) = watch::channel(false);
        GateCall {
            bot_id: s.bot,
            thread_id: s.thread,
            turn_id: 1,
            step: 1,
            call_id: id.into(),
            tool: "shell".into(),
            category: None,
            args: json!({"command": "ls", "machine": machine}),
            stop,
        }
    };
    assert!(matches!(
        g.check(&call(json!("host"), "h1")).await,
        Verdict::Allow(_)
    ));
    assert!(matches!(
        g.check(&call(json!("2"), "h2")).await,
        Verdict::Deny(_)
    ));
    let asked = s.db.read_since(0, 100).await.unwrap();
    assert!(
        asked
            .iter()
            .any(|e| e.data.kind == "gate.asked" && e.data.body.contains("\"machine\":\"2\""))
    );
}

// FR-gate-19, FR-files-6
#[tokio::test]
async fn a_hand_with_a_sandbox_runs_by_the_rules_and_is_told_what_to_close() {
    let (g, s) = gate("nosb-hand-sb", true).await;
    s.db.gate_add_rule(
        s.bot,
        anybot_store::NewGateRule {
            category: "file".into(),
            action: "read".into(),
            target: "~/.ssh/**".into(),
            machine: "*".into(),
            result: "block".into(),
            note: String::new(),
            enabled: true,
            hook: anybot_store::Hook::default(),
        },
    )
    .await
    .unwrap();
    let db = s.db.clone();
    let with = |sandbox: bool| {
        let db = db.clone();
        async move {
            db.add_machine(
                format!("hand-{sandbox}"),
                format!("k{sandbox}"),
                String::new(),
                json!({ "sandbox": sandbox }).to_string(),
                "1".into(),
            )
            .await
            .unwrap()
        }
    };
    let (yes, no) = (with(true).await.to_string(), with(false).await.to_string());
    let g = g.with_timeout(Duration::from_millis(50));
    let run = |machine: &str, id: &str| {
        let (_tx, stop) = watch::channel(false);
        GateCall {
            bot_id: s.bot,
            thread_id: s.thread,
            turn_id: 1,
            step: 1,
            call_id: id.into(),
            tool: "shell".into(),
            category: None,
            args: json!({"command": "ls", "machine": machine}),
            stop,
        }
    };
    // the hand that reports a sandbox: no card
    assert!(matches!(g.check(&run(&yes, "a")).await, Verdict::Allow(_)));
    // the one that does not: asked
    assert!(matches!(g.check(&run(&no, "b")).await, Verdict::Deny(_)));
    // the rules go to the hand as written, not filled in with the host's folders
    assert!(
        g.closed_on(s.bot, &yes)
            .deny_read
            .contains(&"~/.ssh/**".to_owned())
    );
    assert!(g.closed_on(s.bot, "other").deny_read.is_empty());
}
