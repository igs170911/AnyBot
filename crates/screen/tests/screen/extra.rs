//! The `computer` tool as the model sees it, and actions the other files leave out.

use std::sync::Arc;

use anybot_screen::Act;
use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::PermitCheck;
use anybot_tools::test_support::{AcceptAll, AllowAll};
use serde_json::json;

use crate::support::{num, open_world};

#[test]
fn the_tool_is_named_described_and_listed_under_the_screen() {
    let screen = Screen::new(Arc::new(FakeScreen::demo()), Arc::new(AllowAll));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    assert_eq!(tool.name(), "computer");
    assert_eq!(tool.category(), Some("screen"));
    assert!(!tool.description().is_empty());
    assert_eq!(tool.schema(), anybot_screen::schema());
    // every action the tool does is one the model may name
    let schema = tool.schema().to_string();
    for action in anybot_screen::ACTIONS {
        assert!(schema.contains(action), "{action}");
    }
    assert!(tool.notes().iter().all(|n| !n.text.is_empty()));
}

#[tokio::test]
async fn an_action_that_does_not_exist_does_nothing_and_says_so() {
    let w = open_world("screen-extra-unknown").await;
    w.shot().await;
    let out = w.call(json!({"action": "dance"})).await;
    assert!(out.is_error && out.text.contains("dance"), "{}", out.text);
    let none = w.call(json!({})).await;
    assert!(none.is_error && none.text != out.text, "{}", none.text);
    // as a step of a batch it stops the batch before the steps after it
    let steps = json!([{"action": "dance"}, {"action": "key", "key": "Enter"}]);
    let batch = w.call(json!({"action": "batch", "steps": steps})).await;
    assert!(batch.is_error, "{}", batch.text);
    assert!(w.fake.acts().is_empty());
}

#[tokio::test]
async fn a_scroll_that_names_an_element_turns_the_wheel_over_it() {
    let w = open_world("screen-extra-scroll").await;
    let seen = w.shot().await;
    let two = num(&seen.text, "2");
    let out = w
        .call(json!({"action": "scroll", "id": two, "direction": "up", "amount": 2}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let named = w.call(json!({"action": "scroll", "name": "1"})).await;
    assert!(!named.is_error, "{}", named.text);
    let acts = w.fake.acts();
    assert!(
        matches!(
            acts[..],
            [
                Act::Scroll {
                    at: (120, 100),
                    lines: -2
                },
                Act::Scroll {
                    at: (50, 100),
                    lines: 3
                }
            ]
        ),
        "{acts:?}"
    );
}
