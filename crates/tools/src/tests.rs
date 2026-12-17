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
        sees: false,
        more: None,
    };
    let wait = Toolbox::default().find("wait").unwrap();
    let run = tokio::spawn(async move { wait.run(json!({ "seconds": 60 }), ctx).await });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    tx.send_replace(true);
    let out = run.await.unwrap();
    assert!(out.is_error && out.text.contains("停止"));
}

// INV-tool-4
#[test]
fn a_result_the_executor_cut_says_so() {
    assert!(clipped(&"字".repeat(MAX_RESULT_CHARS + 500)));
    assert!(!clipped(&"字".repeat(MAX_RESULT_CHARS)));
    assert!(!clipped("短"));
}

#[test]
fn clip_marks_long_results() {
    let long = "字".repeat(MAX_RESULT_CHARS + 500);
    let c = clip(&long);
    assert!(c.chars().count() < long.chars().count() && c.contains("省略"));
    assert_eq!(clip("短"), "短");
}

/// Takes a permit only for exactly the arguments the gate saw.
struct OnlyRaw;

impl PermitCheck for OnlyRaw {
    fn verify(&self, _tool: &str, args: &Value, _ctx: &ToolContext) -> Result<(), String> {
        if *args == json!({ "seconds": "0" }) {
            Ok(())
        } else {
            Err(format!("signed for other arguments: {args}"))
        }
    }
}

/// Says what it was given.
struct Echo;

impl Tool for Echo {
    fn name(&self) -> &str {
        "echo"
    }
    fn description(&self) -> &str {
        "回聲"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object", "properties": { "seconds": { "type": "number" } } })
    }
    fn run(&self, a: Value, _c: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move { ToolOutput::ok(a.to_string()) })
    }
}

#[tokio::test]
async fn the_permit_is_checked_on_what_was_sent_and_the_tool_gets_it_taken_leniently() {
    let s = setup("tools-lenient", 1).await;
    let check: Arc<dyn PermitCheck> = Arc::new(OnlyRaw);
    let tool = guarded(vec![Arc::new(Echo)], &check).remove(0);
    let ctx = ToolContext {
        db: s.db.clone(),
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        stop: tokio::sync::watch::channel(false).1,
        permit: Permit::unchecked(),
        sees: false,
        more: None,
    };
    let out = tool.run(json!({ "seconds": "0" }), ctx.clone()).await;
    assert_eq!(
        (out.is_error, out.text.as_str()),
        (false, "{\"seconds\":0.0}")
    );
    let out = tool.run(json!({ "seconds": 0 }), ctx).await;
    assert!(out.is_error, "{}", out.text);
}
