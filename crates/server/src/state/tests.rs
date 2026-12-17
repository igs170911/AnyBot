//! The gate and the tools as the program wires them: a tool runs only with
//! the permit the gate signed for that very call (NFR-gate-1, NFR-files-6).

use std::sync::Arc;

use anybot_files::Files;
use anybot_gate::PermissionGate;
use anybot_store::Target;
use anybot_tools::{GateCall, Permit, Tool, ToolContext, Verdict};
use serde_json::{Value, json};

use crate::test_support::vault_of;

struct Wired {
    s: anybot_tools::test_support::Setup,
    gate: PermissionGate,
    files: Files,
    work: std::path::PathBuf,
}

async fn wired(name: &str) -> Wired {
    let s = anybot_tools::test_support::setup(name, 0).await;
    let data = s.db.path().parent().unwrap().to_path_buf();
    let work = std::path::PathBuf::from(format!("{}-work", data.display()));
    anybot_store::scratch::track(&work);
    std::fs::create_dir_all(&work).unwrap();
    let work = work.canonicalize().unwrap();
    for (k, v) in [
        ("bot.work_dir", Value::from(work.to_str().unwrap())),
        ("bot.permission_mode", "allow_all".into()),
    ] {
        s.db.set_setting(k, Target::Bot(s.bot), v, "test")
            .await
            .unwrap();
    }
    let gate = PermissionGate::new(s.db.clone(), data.clone());
    let files = Files::new(vault_of(&s.db)).with_permit_check(gate.permit_check());
    Wired {
        s,
        gate,
        files,
        work,
    }
}

impl Wired {
    fn ctx(&self, call_id: &str, permit: Permit) -> ToolContext {
        ToolContext {
            db: self.s.db.clone(),
            bot_id: self.s.bot,
            thread_id: self.s.thread,
            turn_id: 1,
            step: 1,
            call_id: call_id.into(),
            stop: tokio::sync::watch::channel(false).1,
            permit,
            sees: false,
            more: None,
        }
    }

    async fn permit(&self, call_id: &str, tool: &str, args: &Value) -> Permit {
        let call = GateCall {
            bot_id: self.s.bot,
            thread_id: self.s.thread,
            turn_id: 1,
            step: 1,
            call_id: call_id.into(),
            tool: tool.into(),
            category: Some("files".into()),
            args: args.clone(),
            stop: tokio::sync::watch::channel(false).1,
        };
        match self.gate.check(&call).await {
            Verdict::Allow(p) => p,
            Verdict::Deny(why) => panic!("denied: {why}"),
        }
    }

    fn tool(&self, name: &str) -> Arc<dyn Tool> {
        self.files
            .tools()
            .into_iter()
            .find(|t| t.name() == name)
            .unwrap()
    }
}

use anybot_tools::Gate as _;

// NFR-sys-15
#[tokio::test]
async fn a_tool_runs_with_the_gates_permit_and_refuses_any_other() {
    let w = wired("wired-permit").await;
    std::fs::write(w.work.join("a.txt"), "one").unwrap();
    let args = json!({ "path": "a.txt", "old_text": "one", "new_text": "two" });
    let good = w.permit("c1", "edit_file", &args).await;
    let edit = w.tool("edit_file");
    // the same permit for other arguments, another call or another tool
    let other = json!({ "path": "b.txt", "old_text": "", "new_text": "x" });
    let o = edit.run(other, w.ctx("c1", good.clone())).await;
    assert!(o.is_error && !w.work.join("b.txt").exists(), "{}", o.text);
    assert!(
        edit.run(args.clone(), w.ctx("c2", good.clone()))
            .await
            .is_error
    );
    let sh = json!({ "command": "touch made" });
    assert!(
        w.tool("shell")
            .run(sh, w.ctx("c1", good.clone()))
            .await
            .is_error
    );
    assert!(!w.work.join("made").exists());
    // a made-up permit, or one with its text changed
    let forged = Permit::signed(format!("{}0", good.token()));
    assert!(edit.run(args.clone(), w.ctx("c1", forged)).await.is_error);
    assert_eq!(
        std::fs::read_to_string(w.work.join("a.txt")).unwrap(),
        "one"
    );
    // the real one works
    let o = edit.run(args, w.ctx("c1", good)).await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(
        std::fs::read_to_string(w.work.join("a.txt")).unwrap(),
        "two"
    );
}

#[tokio::test]
async fn a_shutdown_begun_before_anyone_listens_is_still_seen() {
    let db = crate::test_support::temp_db("state-early-shutdown");
    let state = crate::AppState::new(db.clone(), vault_of(&db));
    state.begin_shutdown();
    tokio::time::timeout(std::time::Duration::from_secs(2), state.shutting_down())
        .await
        .expect("shutting_down() resolves after an earlier begin_shutdown()");
}

// FR-bot-16, FR-br-1
#[tokio::test]
async fn a_bot_with_the_browser_switch_on_is_offered_browser_and_web_fetch() {
    let s = anybot_tools::test_support::setup("state_browser", 0).await;
    let state = crate::AppState::new(s.db.clone(), vault_of(&s.db));
    let names = |tools: Vec<Arc<dyn Tool>>| -> Vec<String> {
        tools.iter().map(|t| t.name().to_owned()).collect()
    };
    let on = names(state.agent().toolbox().offered(&s.db, s.bot).await);
    assert!(on.contains(&"browser".to_owned()), "on by default: {on:?}");
    s.db.set_setting(
        "bot.tools.browser",
        Target::Bot(s.bot),
        json!(false),
        "test",
    )
    .await
    .unwrap();
    let off = state.agent().toolbox().offered(&s.db, s.bot).await;
    assert!(
        !names(off).contains(&"browser".to_owned()),
        "off when the switch is off"
    );
    s.db.set_setting("bot.tools.browser", Target::Bot(s.bot), json!(true), "test")
        .await
        .unwrap();
    let on = names(state.agent().toolbox().offered(&s.db, s.bot).await);
    assert!(on.contains(&"browser".to_owned()), "{on:?}");
    assert!(on.contains(&"web_fetch".to_owned()), "{on:?}");
    assert!(on.contains(&"web_search".to_owned()), "{on:?}");
}

// FR-sec-13: the browser the program wires can fill saved secrets, so `type` with a
// `secret` does not stop at "no vault" (it goes on to need a tab).
#[tokio::test]
async fn the_browser_tool_of_the_program_has_the_vault() {
    let s = anybot_tools::test_support::setup("state-browser-vault", 0).await;
    let state = crate::AppState::new(s.db.clone(), vault_of(&s.db));
    let check: Arc<dyn anybot_tools::PermitCheck> = Arc::new(anybot_tools::test_support::AcceptAll);
    let tools = state.browser.tools(&check);
    let tool = tools.iter().find(|t| t.name() == "browser").unwrap();
    let (ctx, _stop) = s.ctx("call-1");
    let args = json!({"action": "type", "secret": 1, "field": "password"});
    let out = tool.run(args, ctx).await;
    assert!(out.is_error);
    assert!(!out.text.contains("秘密庫"), "{}", out.text);
}

// the retry waits can be replaced after the state is made (the tests use none); the state keeps its database
#[tokio::test]
async fn other_retry_waits_rebuild_the_agent_on_the_same_database() {
    let db = crate::test_support::temp_db("state-backoff");
    let vault = vault_of(&db);
    let none = anybot_provider::Backoff {
        base: std::time::Duration::ZERO,
        retry_after_cap: std::time::Duration::ZERO,
        jitter: false,
    };
    let state = crate::AppState::new(db.clone(), vault).with_backoff(none);
    assert_eq!(state.db().path(), db.path());
    // winding down with nothing running leaves nothing to wait for
    state.wind_down().await;
}
