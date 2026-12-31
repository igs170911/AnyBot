//! A window nothing can be read of (12-30: the desktop's accessibility service was gone): which picture of it a look
//! gave is told, so reading on is not taken for going round in circles, and nothing is sent from it unread.

use std::sync::Arc;
use std::time::Duration;

use anybot_core::evidence::fingerprint;
use anybot_screen::test_support::FakeScreen;
use anybot_screen::{Act, Screen};
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use serde_json::{Value, json};

const SCENE: &str = r#"{"width": 800, "height": 600, "start": "threads", "screens": {
  "threads": { "program": "Google-chrome", "title": "Threads", "elements": [] },
  "unknown": { "program": "", "title": "", "elements": [] },
  "drawing": { "program": "Gimp", "title": "Drawing", "elements": [] },
  "readable": { "program": "Google-chrome", "title": "Threads", "elements": [
    {"key":"box","role":"text field","name":"Write a reply","rect":[100,100,500,80]},
    {"key":"like","role":"button","name":"Like","rect":[100,200,100,40]}
  ]}
}}"#;

struct Rig {
    fake: FakeScreen,
    setup: Setup,
    tool: Arc<dyn Tool>,
}

/// A Bot in front of the scene `start`, which it has looked at.
async fn rig(name: &str, start: &str) -> Rig {
    let fake = FakeScreen::new(SCENE);
    fake.show(start);
    let screen =
        Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let r = Rig {
        fake,
        setup: setup(name, 0).await,
        tool,
    };
    r.ok(json!({"action": "screenshot"})).await;
    r
}

impl Rig {
    async fn call(&self, args: Value) -> ToolOutput {
        let (mut ctx, _stop) = self.setup.ctx("c1");
        ctx.sees = true;
        self.tool.run(args, ctx).await
    }

    async fn ok(&self, args: Value) -> String {
        let out = self.call(args.clone()).await;
        assert!(!out.is_error, "{args}: {}", out.text);
        out.text
    }

    /// `args` is refused, nothing is sent to the screen, and the Bot is told `why`.
    async fn refused(&self, args: Value, why: &str) {
        let sent = self.fake.acts().len();
        let out = self.call(args.clone()).await;
        assert!(
            out.is_error && out.text.contains(why),
            "{args}: {}",
            out.text
        );
        assert_eq!(self.fake.acts().len(), sent, "{args} was sent");
        // INV-post-4: the next one is tried after a look
        self.ok(json!({"action": "screenshot"})).await;
    }
}

fn click() -> Value {
    json!({"action": "click", "x": 600, "y": 400})
}

// INV-screen-16, INV-turn-9: Ghost 12-30 20:25, Sunny 12-31 04:15: four different pictures, two texts, "stuck"
#[tokio::test]
async fn scrolling_and_looking_at_what_cannot_be_read_says_something_new_each_time() {
    let r = rig("blind-reading", "threads").await;
    let (scroll, look) = (
        json!({"action": "scroll", "amount": 2}),
        json!({"action": "screenshot"}),
    );
    let mut told = Vec::new();
    for _ in 0..3 {
        told.push(fingerprint(&r.ok(scroll.clone()).await));
        told.push(fingerprint(&r.ok(look.clone()).await));
    }
    let different: std::collections::HashSet<_> = told.iter().collect();
    assert_eq!(different.len(), told.len(), "each was another picture");
}

// INV-screen-16
#[tokio::test]
async fn what_changes_nothing_or_goes_back_to_a_picture_seen_before_says_the_same_again() {
    let r = rig("blind-same", "threads").await;
    let tab = json!({"action": "key", "key": "Tab"});
    assert_eq!(r.ok(tab.clone()).await, r.ok(tab).await);
    let scroll = |way: &str| json!({"action": "scroll", "amount": 2, "direction": way});
    let first = (r.ok(scroll("down")).await, r.ok(scroll("up")).await);
    let second = (r.ok(scroll("down")).await, r.ok(scroll("up")).await);
    assert_eq!(first, second, "down and up, over and over");
    assert_ne!(first.0, first.1);
}

// INV-post-3
#[tokio::test]
async fn words_typed_into_a_browser_that_cannot_be_read_are_not_sent() {
    for start in ["threads", "unknown"] {
        let r = rig(&format!("blind-send-{start}"), start).await;
        r.ok(json!({"action": "type", "text": "我家寶寶也是這樣"}))
            .await;
        r.refused(click(), "讀不到").await;
        r.refused(
            json!({"action": "long_press", "x": 600, "y": 400}),
            "讀不到",
        )
        .await;
        for key in ["ctrl+Return", "Return", "space"] {
            r.refused(json!({"action": "key", "key": key}), "讀不到")
                .await;
        }
        // in a batch as well, and saying it again changes nothing
        let steps = json!([{"action": "scroll"}, click()]);
        let out = r.call(json!({"action": "batch", "steps": steps})).await;
        assert!(out.is_error && out.text.contains("讀不到"), "{}", out.text);
        let clicked = |a: &Act| matches!(a, Act::Click { .. } | Act::Press { .. });
        assert!(!r.fake.acts().iter().any(clicked));
    }
}

// INV-post-3
#[tokio::test]
async fn a_line_end_typed_into_a_browser_that_cannot_be_read_is_not_typed() {
    let r = rig("blind-line-end", "threads").await;
    // Hanna 12-30 16:28: an address with a line end, typed into a reply box, was posted
    let address = "threads.com/@someone/replies\n";
    r.refused(json!({"action": "type", "text": address}), "ctrl+l")
        .await;
    r.refused(
        json!({"action": "type", "x": 300, "y": 60, "text": address}),
        "ctrl+l",
    )
    .await;
}

// INV-post-3
#[tokio::test]
async fn a_page_that_cannot_be_read_can_be_read_on_left_and_opened() {
    let r = rig("blind-leave", "threads").await;
    // nothing was typed: everything can be pressed
    r.ok(click()).await;
    r.ok(json!({"action": "key", "key": "Return"})).await;
    // an address goes into the address bar
    let go = async || {
        r.ok(json!({"action": "key", "key": "ctrl+l"})).await;
        r.ok(json!({"action": "type", "text": "threads.com/@a\n"}))
            .await;
    };
    go().await;
    r.ok(click()).await;
    // a draft is left with its page
    r.ok(json!({"action": "type", "text": "寫到一半"})).await;
    r.refused(click(), "讀不到").await;
    r.ok(json!({"action": "scroll"})).await;
    go().await;
    r.ok(json!({"action": "click", "x": 500, "y": 300})).await;
    // or taken out again
    r.ok(json!({"action": "type", "text": "寫到一半"})).await;
    r.ok(json!({"action": "key", "key": "ctrl+a"})).await;
    r.refused(click(), "讀不到").await;
    r.ok(json!({"action": "key", "key": "ctrl+a"})).await;
    r.ok(json!({"action": "key", "key": "Delete"})).await;
    r.ok(click()).await;
}

// INV-post-3
#[tokio::test]
async fn a_program_that_is_no_browser_and_a_page_that_can_be_read_are_not_held_back() {
    let r = rig("blind-others", "drawing").await;
    r.ok(json!({"action": "type", "text": "title\n"})).await;
    r.ok(click()).await;
    let r = rig("blind-readable", "readable").await;
    r.ok(json!({"action": "type", "name": "Write a reply", "text": "一樣"}))
        .await;
    r.ok(json!({"action": "click", "name": "Like"})).await;
}

// INV-post-3
#[tokio::test]
async fn that_no_window_can_be_read_here_is_told_once_a_turn_and_as_the_reason() {
    const SERVICE: &str = "無障礙服務連不上";
    let r = rig("blind-service", "threads").await;
    let look = json!({"action": "screenshot"});
    assert!(!r.ok(look.clone()).await.contains(SERVICE), "one window");
    r.fake.set_unreadable(true);
    assert!(r.ok(look.clone()).await.starts_with("注意：這台桌面的"));
    assert!(!r.ok(look.clone()).await.contains(SERVICE), "told already");
    r.ok(json!({"action": "type", "text": "一樣"})).await;
    r.refused(click(), SERVICE).await;
    let (mut ctx, _stop) = r.setup.ctx("c2");
    ctx.turn_id += 1;
    let out = r.tool.run(look, ctx).await;
    assert!(out.text.contains(SERVICE), "the next turn: {}", out.text);
}
