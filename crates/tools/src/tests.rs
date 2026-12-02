//! Tests of the toolbox, the gate seam and the built-in tools.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::test_support::setup;
use crate::*;

struct Fixed(&'static str, Option<&'static str>);

impl Tool for Fixed {
    fn name(&self) -> &str {
        self.0
    }
    fn description(&self) -> &str {
        "測試"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object" })
    }
    fn category(&self) -> Option<&str> {
        self.1
    }
    fn run(&self, _a: Value, _c: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async { ToolOutput::ok("好") })
    }
}

struct HidesBash;

impl Gate for HidesBash {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny("不行".into()) })
    }
    fn hides(&self, _bot: i64, tool: &str) -> bool {
        tool == "bash"
    }
}

async fn names(b: &Toolbox, s: &crate::test_support::Setup) -> Vec<String> {
    let mut v: Vec<String> = b
        .offered(&s.db, s.bot)
        .await
        .iter()
        .map(|t| t.name().to_owned())
        .collect();
    v.sort();
    v
}

#[tokio::test]
async fn only_tools_the_bot_may_use_are_offered() {
    let s = setup("tools-offered", 1).await;
    let mut b = Toolbox::empty();
    b.register(Arc::new(Fixed("free", None)));
    b.register(Arc::new(Fixed("read", Some("files"))));
    assert_eq!(names(&b, &s).await, ["free"]);
    let target = anybot_store::Target::Bot(s.bot);
    s.db.set_setting("bot.tools.files", target, true.into(), "test")
        .await
        .unwrap();
    assert_eq!(names(&b, &s).await, ["free", "read"]);
}

#[tokio::test]
async fn a_tool_the_gate_hides_is_not_offered() {
    let s = setup("tools-hidden", 1).await;
    let mut b = Toolbox::empty().with_gate(Arc::new(HidesBash));
    b.register(Arc::new(Fixed("bash", None)));
    b.register(Arc::new(Fixed("free", None)));
    assert_eq!(names(&b, &s).await, ["free"]);
}

fn call_of(tool: &str) -> GateCall {
    let (_tx, stop) = tokio::sync::watch::channel(false);
    GateCall {
        bot_id: 1,
        thread_id: 1,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        tool: tool.into(),
        category: None,
        args: json!({}),
        stop,
    }
}

#[tokio::test]
async fn the_default_gate_refuses_everything() {
    let b = Toolbox::default();
    assert!(matches!(
        b.gate().check(&call_of("now")).await,
        Verdict::Deny(_)
    ));
    assert!(matches!(
        Toolbox::empty().gate().check(&call_of("shell")).await,
        Verdict::Deny(_)
    ));
}

/// Says whether the permit is the one it was told to accept.
struct OnlyToken(&'static str);

impl PermitCheck for OnlyToken {
    fn verify(&self, _tool: &str, _args: &Value, ctx: &ToolContext) -> Result<(), String> {
        (ctx.permit.token() == self.0)
            .then_some(())
            .ok_or_else(|| "偽造".into())
    }
}

#[tokio::test]
async fn a_guarded_tool_runs_only_with_a_permit_that_checks() {
    let s = setup("tools-guarded", 1).await;
    let (_tx, stop) = tokio::sync::watch::channel(false);
    let ctx = |token: &str| ToolContext {
        db: s.db.clone(),
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        stop: stop.clone(),
        permit: Permit::signed(token.into()),
    };
    let check: Arc<dyn PermitCheck> = Arc::new(OnlyToken("good"));
    let tools = guarded(vec![Arc::new(Fixed("act", None))], &check);
    let ok = tools[0].run(json!({}), ctx("good")).await;
    assert_eq!(ok.text, "好");
    let bad = tools[0].run(json!({}), ctx("forged")).await;
    assert!(bad.is_error && bad.text.contains("偽造") && !bad.text.contains("好"));
    let none: Arc<dyn PermitCheck> = Arc::new(RefuseAll);
    let shut = guarded(vec![Arc::new(Fixed("act", None))], &none);
    assert!(shut[0].run(json!({}), ctx("good")).await.is_error);
}

#[tokio::test]
async fn wait_stops_when_the_user_stops() {
    let s = setup("tools-wait", 1).await;
    let (tx, stop) = tokio::sync::watch::channel(false);
    let ctx = ToolContext {
        db: s.db.clone(),
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        stop,
        permit: Permit::unchecked(),
    };
    let wait = Toolbox::default().find("wait").unwrap();
    let run = tokio::spawn(async move { wait.run(json!({ "seconds": 60 }), ctx).await });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    tx.send_replace(true);
    let out = run.await.unwrap();
    assert!(out.is_error && out.text.contains("停止"));
}

#[test]
fn utc_text_is_a_calendar_time() {
    assert_eq!(utc_text(0), "1970-01-01 00:00:00");
    assert_eq!(utc_text(1_800_000_000), "2027-01-15 08:00:00");
    assert_eq!(utc_text(951_782_400 + 86_399), "2000-02-29 23:59:59");
}

#[test]
fn clip_marks_long_results() {
    let long = "字".repeat(MAX_RESULT_CHARS + 500);
    let c = clip(&long);
    assert!(c.chars().count() < long.chars().count() && c.contains("省略"));
    assert_eq!(clip("短"), "短");
}
