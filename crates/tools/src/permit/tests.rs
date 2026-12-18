//! Tests of the permit check in front of every acting tool.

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
        "test"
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

/// Says whether the permit is the one it was told to accept.
struct OnlyToken(&'static str);

impl PermitCheck for OnlyToken {
    fn verify(&self, _tool: &str, _args: &Value, ctx: &ToolContext) -> Result<(), String> {
        (ctx.permit.token() == self.0)
            .then_some(())
            .ok_or_else(|| "偽造".into())
    }
}

// NFR-gate-1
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
        sees: false,
        more: None,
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

#[test]
fn a_guarded_tool_keeps_the_items_field_of_what_it_wraps() {
    let check: Arc<dyn PermitCheck> = Arc::new(RefuseAll);
    let inner: Arc<dyn Tool> = Arc::new(crate::test_support::StepsTool);
    let plain: Arc<dyn Tool> = Arc::new(Fixed("t", None));
    let wrapped = guarded(vec![inner, plain], &check);
    assert_eq!(wrapped[0].items_field(&json!({})), Some("steps"));
    assert_eq!(wrapped[1].items_field(&json!({})), None);
}
