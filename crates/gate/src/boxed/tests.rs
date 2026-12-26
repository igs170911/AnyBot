//! Which commands run in the box without a card (INV-box-2).

use std::time::Duration;

use anybot_core::capabilities::{CapabilityId, CapabilityLevel};
use anybot_store::NewGateRule;
use anybot_tools::test_support::{Setup as Tools, setup};
use anybot_tools::{Gate, Verdict};
use proptest::prelude::*;
use serde_json::{Value, json};
use tokio::sync::watch;

use super::*;

fn call(s: &Tools, thread_id: i64, args: Value) -> GateCall {
    GateCall {
        bot_id: s.bot,
        thread_id,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        tool: "shell".into(),
        category: Some("files".into()),
        args,
        stop: watch::channel(false).1,
    }
}

/// A Bot that may develop, a gate on a machine with the box, and a conversation in `dir`.
async fn at(name: &str, dir: &str) -> (Tools, PermissionGate, i64) {
    let s = setup(name, 1).await;
    s.db.gate_apply_capability(s.bot, CapabilityId::Files, CapabilityLevel::Develop, "test")
        .await
        .unwrap();
    let g = PermissionGate::new(s.db.clone(), "/h/u".into())
        .with_box_support(true)
        .with_timeout(Duration::from_millis(30));
    let t = s.db.create_project_thread(s.bot, dir.into()).await.unwrap();
    let t = t.unwrap().id;
    (s, g, t)
}

/// How it came out: `None` when it was not let through, else whether in the box.
async fn run(g: &PermissionGate, c: &GateCall) -> Option<bool> {
    let would = g.would_allow(c).await;
    let got = match g.check(c).await {
        Verdict::Allow(p) => Some(p.is_boxed()),
        Verdict::Deny(_) => None,
    };
    assert_eq!(would, got.is_some(), "{}", c.args);
    got
}

// INV-box-2
#[tokio::test]
async fn a_command_no_rule_is_about_runs_in_the_box_and_the_rest_as_before() {
    let (s, g, t) = at("box-which", "/code/app").await;
    let sh = |line: &str| call(&s, t, json!({ "command": line }));
    for line in [
        "python3 tools/gen.py",
        "node -e 'console.log(1)'",
        "python3 - <<'EOF'\nprint(1)\nEOF",
        "for f in *.py; do python3 $f; done",
        "rm -r build && ./run.sh > /tmp/out",
    ] {
        assert_eq!(run(&g, &sh(line)).await, Some(true), "{line}");
    }
    // a rule lets these through: as always, no box
    assert_eq!(run(&g, &sh("cargo test")).await, Some(false));
    for line in [
        "curl https://example.com",
        "git reset --hard",
        "python3 a.py && git push",
        "python3 /h/u/other/x.py",
        "cat /h/u/notes.txt",
        "echo x > /h/u/notes.txt",
        "sudo python3 a.py",
        "python3 a.py {{secret:key}}",
        "/usr/bin/docker run x",
    ] {
        assert_eq!(run(&g, &sh(line)).await, None, "{line}");
    }
    for more in ["outside", "interactive"] {
        let c = call(&s, t, json!({ "command": "python3 a.py", more: true }));
        assert_eq!(run(&g, &c).await, None, "{more}");
    }
    let c = call(&s, t, json!({ "command": "python3 a.py", "env": ["key"] }));
    assert_eq!(run(&g, &c).await, None);
}

// INV-box-2
#[tokio::test]
async fn no_box_without_a_project_the_right_to_develop_or_a_machine_that_has_it() {
    let (s, g, t) = at("box-who", "/code/app").await;
    let args = json!({ "command": "python3 a.py" });
    assert_eq!(run(&g, &call(&s, t, args.clone())).await, Some(true));
    assert_eq!(run(&g, &call(&s, s.thread, args.clone())).await, None);
    // an external agent's own command runs by itself, where the box is not
    let mut theirs = call(&s, t, args.clone());
    theirs.category = None;
    assert_eq!(run(&g, &theirs).await, None);
    let away = call(&s, t, json!({ "command": "python3 a.py", "machine": "7" }));
    assert_eq!(run(&g, &away).await, None);
    for wide in ["/", "/h", "/h/u"] {
        let w =
            s.db.create_project_thread(s.bot, wide.into())
                .await
                .unwrap();
        let c = call(&s, w.unwrap().id, args.clone());
        assert_eq!(run(&g, &c).await, None, "{wide}");
    }
    let bare = g.clone().with_box_support(false);
    assert_eq!(run(&bare, &call(&s, t, args.clone())).await, None);
    let g = g.with_box_support(true);
    let level = CapabilityLevel::Workspace;
    s.db.gate_apply_capability(s.bot, CapabilityId::Files, level, "test")
        .await
        .unwrap();
    assert_eq!(run(&g, &call(&s, t, args)).await, None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    // INV-box-2: whatever the command, a rule that asks about its program or blocks it wins
    #[test]
    fn a_rule_always_comes_before_the_box(
        prog in "[a-z]{3,8}x", rest in "[a-z ]{0,10}", block in any::<bool>(), before in "(|true && |cat <<E; |x=\\$y )"
    ) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let (s, g, t) = at("box-prop", "/code/app").await;
            let rule = NewGateRule {
                category: "command".into(), action: "run".into(), target: prog.clone(), machine: "*".into(),
                result: if block { "block" } else { "ask" }.into(), note: String::new(), enabled: true, hook: Default::default(),
            };
            let c = call(&s, t, json!({ "command": format!("{before}{prog} {rest}") }));
            prop_assert_eq!(run(&g, &c).await, Some(true));
            s.db.gate_add_rule(s.bot, rule).await.unwrap();
            prop_assert_eq!(run(&g, &c).await, None);
            Ok(())
        })?;
    }
}
