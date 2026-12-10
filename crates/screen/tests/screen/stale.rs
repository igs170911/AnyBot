//! Element numbers belong to the look they came from (#685): a number whose element is gone, or is now another one,
//! is refused with the fresh list instead of being clicked.

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use serde_json::{Value, json};

const SCENE: &str = r#"{"width": 800, "height": 600, "start": "a", "screens": {
  "a": { "program": "app", "title": "A", "elements": [
    {"key":"go","role":"button","name":"Like","rect":[10,10,100,40]},
    {"key":"other","role":"button","name":"Share","rect":[10,80,100,40]}
  ]},
  "b": { "program": "app", "title": "A", "elements": [
    {"key":"go","role":"button","name":"Unlike","rect":[10,10,100,40]},
    {"key":"cover","role":"label","name":"Banner","rect":[0,0,120,30]}
  ]}
}}"#;

struct Rig {
    fake: FakeScreen,
    setup: Setup,
    tool: Arc<dyn Tool>,
}

async fn rig(name: &str) -> Rig {
    let fake = FakeScreen::new(SCENE);
    let screen =
        Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let r = Rig {
        fake,
        setup: setup(name, 0).await,
        tool,
    };
    let look = r.call(json!({"action": "screenshot"})).await;
    assert!(look.text.contains("[1] button「Like」"), "{}", look.text);
    r
}

impl Rig {
    async fn call(&self, args: Value) -> ToolOutput {
        let (ctx, _stop) = self.setup.ctx("c1");
        self.tool.run(args, ctx).await
    }

    fn clicks(&self) -> usize {
        let acts = self.fake.acts();
        acts.iter()
            .filter(|a| matches!(a, anybot_screen::Act::Click { .. }))
            .count()
    }
}

// FR-scr-12
#[tokio::test]
async fn a_number_that_is_now_another_element_is_refused_with_the_new_list() {
    let r = rig("stale-other").await;
    r.fake.show("b");
    let out = r.call(json!({"action": "click", "id": 1})).await;
    assert!(
        out.is_error && out.text.contains("畫面變了"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("Like") && out.text.contains("[1] button「Unlike」"),
        "{}",
        out.text
    );
    assert_eq!(r.clicks(), 0);
    // the Bot has now been given the new list: the number is the one it was told
    let again = r.call(json!({"action": "click", "id": 1})).await;
    assert!(!again.is_error, "{}", again.text);
    assert_eq!(r.clicks(), 1);
}

// FR-scr-12
#[tokio::test]
async fn a_number_whose_element_is_gone_is_refused() {
    let r = rig("stale-gone").await;
    r.fake.show("b");
    let out = r.call(json!({"action": "click", "id": 2})).await;
    assert!(
        out.is_error && out.text.contains("已經不見了"),
        "{}",
        out.text
    );
    assert_eq!(r.clicks(), 0);
}

// FR-scr-12
#[tokio::test]
async fn a_number_of_an_unchanged_screen_is_clicked() {
    let r = rig("stale-same").await;
    let out = r.call(json!({"action": "click", "id": 2})).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(r.clicks(), 1);
}
