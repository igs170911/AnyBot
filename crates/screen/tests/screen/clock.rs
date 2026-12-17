//! The time of an action is kept by phase, adds up to the whole, and starts again with the next action (M6-polish.1).

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::PermitCheck;
use anybot_tools::test_support::{AcceptAll, AllowAll, setup};
use serde_json::json;

#[tokio::test]
async fn a_click_is_timed_in_phases_that_add_up_to_its_whole_time() {
    let screen = Screen::new(Arc::new(FakeScreen::demo()), Arc::new(AllowAll))
        .with_settle(Duration::from_millis(5));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let s = setup("screen-clock", 0).await;
    assert!(screen.last_timing().is_none());
    let (ctx, _stop) = s.ctx("c1");
    let out = tool.run(json!({"action": "screenshot"}), ctx).await;
    assert!(!out.is_error, "{}", out.text);
    let look = screen.last_timing().unwrap_or_default();
    // the first look read the screen; the click after it found that look still true
    let read = look.parts().iter().find(|p| p.0 == "read").map(|p| p.1);
    assert!(
        read.is_some_and(|d| d > Duration::ZERO),
        "{:?}",
        look.parts()
    );
    let (ctx, _stop) = s.ctx("c2");
    let out = tool.run(json!({"action": "click", "name": "1"}), ctx).await;
    assert!(!out.is_error, "{}", out.text);
    let t = screen.last_timing().unwrap_or_default();
    let parts = t.parts();
    let sum: Duration = parts.iter().map(|p| p.1).sum();
    assert_eq!(sum, t.total, "{parts:?}");
    assert_ne!(t, look, "the next action starts again");
    for name in ["look", "gate", "send", "glance", "nap", "outcome"] {
        let got = parts.iter().find(|p| p.0 == name).map(|p| p.1);
        assert!(got.is_some_and(|d| d > Duration::ZERO), "{name}: {parts:?}");
    }
    // the settle pace is slept at least once, and the sleeps are most of what a fake screen costs
    let nap = parts
        .iter()
        .find(|p| p.0 == "nap")
        .map_or(Duration::ZERO, |p| p.1);
    assert!(nap >= Duration::from_millis(5), "{parts:?}");
}
