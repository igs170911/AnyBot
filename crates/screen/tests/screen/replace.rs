//! #699: `type` puts exactly its text in a field, whatever the field held and whatever part of it was selected (the
//! file manager's rename box selects the name without its extension, and `b.txt` became `b.txt.txt`); and `menu` opens
//! a menu path by the items' names.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::test_support::{AcceptAll, AllowAll, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use proptest::prelude::*;
use serde_json::{Value, json};

const FIELDS: &str = r#"{
  "width": 1280, "height": 720, "start": "fm",
  "screens": {
    "fm": { "program": "org.gnome.Nautilus", "title": "scratch", "elements": [
      {"key":"file","role":"grid cell","name":"a.txt. File","rect":[20,20,200,40]},
      {"key":"box","role":"text box","name":"New Filename","rect":[20,80,300,30]},
      {"key":"entry","role":"entry","name":"Subject","rect":[20,130,300,30]},
      {"key":"text","role":"text","name":"Search","rect":[20,180,300,30]},
      {"key":"edit","role":"edit","name":"To","rect":[20,230,300,30]},
      {"key":"menu","role":"menu","name":"_File","rect":[400,10,60,20],"goto":"open"}
    ]},
    "open": { "program": "org.gnome.Nautilus", "title": "scratch", "elements": [
      {"key":"menu","role":"menu","name":"_File","rect":[400,10,60,20]},
      {"key":"new","role":"menu item","name":"New Window","rect":[400,40,160,20]},
      {"key":"saveas","role":"menu item","name":"Save As…","rect":[400,70,160,20],"goto":"saved"},
      {"key":"quit","role":"menu item","name":"Quit","rect":[400,100,160,20]}
    ]},
    "saved": { "program": "org.gnome.Nautilus", "title": "Save As", "elements": [
      {"key":"name","role":"text field","name":"Name","rect":[20,20,300,30]}
    ]}
  }
}"#;

struct Rig {
    fake: FakeScreen,
    tool: Arc<dyn Tool>,
    setup: anybot_tools::test_support::Setup,
}

async fn rig(name: &str) -> Rig {
    let fake = FakeScreen::new(FIELDS);
    let screen =
        Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    Rig {
        tool: screen.tools(&check).remove(0),
        fake,
        setup: setup(name, 0).await,
    }
}

impl Rig {
    async fn call(&self, args: Value) -> ToolOutput {
        let (ctx, _stop) = self.setup.ctx("c1");
        self.tool.run(args, ctx).await
    }
}

static N: AtomicU32 = AtomicU32::new(0);

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    // INV-screen-2
    // bug: the rename box (`text box`) kept what was not selected and typing added to it (b.txt.txt, #699)
    // bug: Grok named the field `to_id` (as `drag` names where it ends) and got b.txt.txt again (12-11)
    #[test]
    fn typing_into_a_field_leaves_exactly_the_text_whatever_it_held_and_had_selected(
        field in prop_oneof![Just(("box", "New Filename")), Just(("entry", "Subject")), Just(("text", "Search")), Just(("edit", "To"))],
        held in "[a-z.]{0,10}",
        from in 0usize..12,
        len in 0usize..12,
        typed in "[a-z]{1,6}\\.txt",
        how in 0usize..4,
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let k = N.fetch_add(1, Ordering::Relaxed);
        rt.block_on(async {
            let r = rig(&format!("screen-replace-prop{k}")).await;
            let look = r.call(json!({"action": "screenshot"})).await;
            r.fake.holding(field.0, &held, from, from + len);
            let number = crate::support::num(&look.text, field.1);
            let target = match how {
                0 => json!({"action": "type", "id": number, "text": typed}),
                1 => json!({"action": "type", "name": field.1, "text": typed}),
                2 => json!({"action": "type", "to_id": number, "text": typed}),
                _ => json!({"action": "type", "to_name": field.1, "text": typed}),
            };
            let out = r.call(target).await;
            prop_assert!(!out.is_error, "{}", out.text);
            prop_assert_eq!(r.fake.typed(field.0), typed.clone());
            // `append` keeps what was there
            r.fake.holding(field.0, &typed, typed.len(), typed.len());
            r.call(json!({"action": "type", "name": field.1, "text": "x", "append": true})).await;
            prop_assert_eq!(r.fake.typed(field.0), format!("{typed}x"));
            Ok(())
        })?;
    }
}

#[tokio::test]
async fn a_menu_path_is_opened_item_by_item_by_name() {
    let r = rig("screen-menu").await;
    r.call(json!({"action": "screenshot"})).await;
    let out = r
        .call(json!({"action": "menu", "path": ["File", "Save As..."]}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("Save As"), "{}", out.text);
    let clicks = r
        .fake
        .acts()
        .into_iter()
        .filter_map(|a| match a {
            anybot_screen::Act::Click { element, .. } => element.map(|e| e.key),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(clicks, ["menu", "saveas"]);
    // the step answers with the window it led to
    assert!(out.text.contains("Name"), "{}", out.text);
}

#[tokio::test]
async fn a_menu_item_that_is_not_there_stops_with_the_items_that_are() {
    let r = rig("screen-menu-miss").await;
    r.call(json!({"action": "screenshot"})).await;
    let out = r
        .call(json!({"action": "menu", "path": ["File", "Export"]}))
        .await;
    assert!(out.is_error, "{}", out.text);
    for name in ["Export", "New Window", "Save As", "Quit"] {
        assert!(out.text.contains(name), "{name}: {}", out.text);
    }
    let bare = r.call(json!({"action": "menu"})).await;
    assert!(bare.is_error);
}
