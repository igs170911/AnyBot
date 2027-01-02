//! Security and cancellation regression tests for screen `batch`, `wait` and `hand_over_computer`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_tools::test_support::{AcceptAll, AllowAll, setup};
use anybot_tools::{
    BoxFuture, Gate, GateCall, NoBrowserPage, Permit, PermitCheck, Questions, Verdict,
};
use serde_json::json;

use crate::screen::Screen;
use crate::test_support::FakeScreen;

/// A gate that denies every `look` (and optionally `operate`) call on the screen.
struct DenyLook {
    deny_operate: bool,
}

impl Gate for DenyLook {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            let action = call.args.get("action").and_then(serde_json::Value::as_str);
            if action == Some("look") || (self.deny_operate && action == Some("operate")) {
                return Verdict::Deny("blocked by policy".to_owned());
            }
            Verdict::Allow(Permit::unchecked())
        })
    }
}

#[tokio::test]
async fn batch_first_step_failure_respects_look_gate() {
    let s = setup("scr-batch-gate", 1).await;
    let (mut ctx, _stop) = s.ctx("c1");
    ctx.sees = true;
    let fake = Arc::new(FakeScreen::demo());
    let screen =
        Screen::new(fake, Arc::new(DenyLook { deny_operate: true })).with_settle(Duration::ZERO);
    let out = crate::batch::run(
        &screen,
        &ctx,
        &json!({
            "action": "batch",
            "steps": [
                {"action": "click", "name": "1"},
                {"action": "click", "name": "2"}
            ]
        }),
    )
    .await;
    match out {
        Err(why) => assert!(why.contains("blocked by policy"), "{why}"),
        Ok(o) => {
            assert!(o.is_error, "first step was denied");
            assert!(
                o.detail.is_none(),
                "must not leak screenshot when look is denied"
            );
            assert!(
                !o.text.contains("Display") && !o.text.contains("Open files"),
                "must not leak element list when look is denied: {}",
                o.text
            );
        }
    }
}

#[tokio::test]
async fn wait_respects_look_gate() {
    let s = setup("scr-wait-gate", 1).await;
    let (mut ctx, _stop) = s.ctx("c2");
    ctx.sees = true;
    let fake = Arc::new(FakeScreen::demo());
    let screen = Screen::new(
        fake,
        Arc::new(DenyLook {
            deny_operate: false,
        }),
    )
    .with_settle(Duration::ZERO);
    let res = crate::wait::run(
        &screen,
        &ctx,
        &json!({"action": "wait", "text": "Calculator", "timeout": 1}),
    )
    .await;
    let Err(why) = res else {
        panic!("wait must be refused when look is denied");
    };
    assert!(why.contains("blocked by policy"), "{why}");
}

#[tokio::test]
async fn wait_does_not_match_redacted_sensitive_text() {
    let s = setup("scr-wait-mask", 1).await;
    let (ctx, _stop) = s.ctx("c3");
    let fake = Arc::new(FakeScreen::demo());
    fake.show("card");
    let screen = Screen::new(fake, Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let out = crate::wait::run(
        &screen,
        &ctx,
        &json!({"action": "wait", "text": "482913", "timeout": 1}),
    )
    .await
    .expect("wait completes with timeout");
    assert!(
        out.is_error,
        "redacted OTP must not satisfy wait condition: {}",
        out.text
    );
}

#[tokio::test]
async fn wait_aborts_promptly_when_stop_is_set() {
    let s = setup("scr-wait-stop", 1).await;
    let (ctx, stop) = s.ctx("c4");
    let fake = Arc::new(FakeScreen::demo());
    let screen = Screen::new(fake, Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let started = Instant::now();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        let _ = stop.send(true);
    });
    let res = crate::wait::run(
        &screen,
        &ctx,
        &json!({"action": "wait", "text": "never_appears_xyz", "timeout": 3}),
    )
    .await;
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "wait should stop promptly, took {:?}",
        started.elapsed()
    );
    assert!(res.is_err(), "stopped wait should return Err");
}

#[tokio::test]
async fn hand_over_respects_look_gate() {
    let s = setup("scr-hand-gate", 1).await;
    let (mut ctx, _stop) = s.ctx("c5");
    ctx.sees = true;
    let fake = Arc::new(FakeScreen::demo());
    let screen = Screen::new(
        fake,
        Arc::new(DenyLook {
            deny_operate: false,
        }),
    )
    .with_settle(Duration::ZERO);
    let q = Questions::default();
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen
        .hand_over_tools(q.clone(), Arc::new(NoBrowserPage), &check)
        .remove(0);
    let thread = ctx.thread_id;
    let handle = tokio::spawn(async move {
        tool.run(
            json!({"instruction": "請輸入驗證碼", "where": "screen"}),
            ctx,
        )
        .await
    });
    for _ in 0..200 {
        if !s.bodies("loop.paused").await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let _ = q.answer(thread, crate::words::HAND_DONE.to_owned());
    let out = handle.await.expect("handover finishes");
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.detail.is_none(),
        "must not leak screenshot when look is denied"
    );
    assert!(
        !out.text.contains("Display"),
        "must not leak element list when look is denied: {}",
        out.text
    );
}

struct FailAct(Arc<FakeScreen>);

impl crate::backend::Backend for FailAct {
    fn status(&self) -> BoxFuture<'_, crate::backend::Status> {
        self.0.status()
    }
    fn shot(&self) -> BoxFuture<'_, crate::backend::Result<crate::backend::Shot>> {
        self.0.shot()
    }
    fn front(&self) -> BoxFuture<'_, crate::backend::Result<crate::backend::App>> {
        self.0.front()
    }
    fn act(&self, _: crate::backend::Act) -> BoxFuture<'_, crate::backend::Result<()>> {
        Box::pin(async {
            Err(crate::backend::Error::Failed(
                "simulated send failure".into(),
            ))
        })
    }
}

#[tokio::test]
async fn posting_pending_is_cleared_when_send_fails() {
    let s = setup("scr-post-fail", 1).await;
    let (ctx, _stop) = s.ctx("c6");
    let fake = Arc::new(FakeScreen::demo());
    fake.show("code");
    let fail_screen =
        Screen::new(Arc::new(FailAct(fake)), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    fail_screen.posting().draft(ctx.bot_id, "hello reply", true);
    let _ = fail_screen.look(&ctx).await.expect("look");
    let res = crate::act::step(
        &fail_screen,
        &ctx,
        "click",
        &json!({"action": "click", "name": "送出"}),
    )
    .await;
    assert!(res.is_err(), "act failure must propagate");
    assert!(
        !fail_screen.posting().has_pending(ctx.bot_id),
        "failed send must not leave a stale Pending post behind"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn x11_extra_shift_preserves_shift_when_ctrl_is_held() {
    let shift = vec![50];
    // ctrl (37) is held, shift is not: must add shift
    assert_eq!(crate::x11::extra_shift(&[37], shift.clone()), vec![50]);
    // ctrl + shift already held: must not double-press shift
    assert!(crate::x11::extra_shift(&[37, 50], shift.clone()).is_empty());
    // nothing held: add shift
    assert_eq!(crate::x11::extra_shift(&[], shift), vec![50]);
}
