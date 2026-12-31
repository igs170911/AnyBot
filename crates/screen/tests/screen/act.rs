//! The actions: what reaches the screen and what the Bot is told when it cannot.

use anybot_screen::Act;
use serde_json::json;
use std::sync::PoisonError;

use crate::support::{decode, file_of, num, open_world, world};

#[tokio::test]
async fn a_click_by_number_by_name_and_by_point_lands_on_the_same_element() {
    let w = open_world("screen-click").await;
    let first = w.shot().await;
    let one = num(&first.text, "1");
    // another button is clicked in between: the same click again on a screen that did not change is not sent (3b)
    w.call(json!({"action": "click", "id": one})).await;
    w.call(json!({"action": "click", "name": "2"})).await;
    w.call(json!({"action": "click", "name": "1"})).await;
    w.call(json!({"action": "click", "name": "2"})).await;
    w.shot().await;
    // b1 is at (20,80) 60x40 on a 1280 wide screen shown at 1280 (scale 1.0): its middle is (50,100)
    w.call(json!({"action": "click", "x": 50, "y": 100})).await;
    let acts: Vec<Act> = w
        .fake
        .acts()
        .into_iter()
        .filter(|a| matches!(a, Act::Click { at, .. } if *at == (50, 100)))
        .collect();
    assert_eq!(acts.len(), 3);
    for a in &acts {
        match a {
            Act::Click {
                at,
                element,
                right,
                double,
                ..
            } => {
                assert_eq!(*at, (50, 100));
                assert_eq!(element.as_ref().map(|e| e.key.as_str()), Some("b1"));
                assert!(!right && !double);
            }
            other => unreachable!("{other:?}"),
        }
    }
}

#[tokio::test]
async fn a_right_double_click_with_keys_held_is_sent_as_asked() {
    let w = open_world("screen-click-how").await;
    w.shot().await;
    w.call(json!({"action": "click", "name": "2", "button": "right", "double": true, "mods": ["ctrl"]})).await;
    assert!(matches!(
        w.fake.acts().as_slice(),
        [Act::Click { right: true, double: true, mods, .. }] if mods == &["ctrl"]
    ));
}

#[tokio::test]
async fn a_click_that_cannot_be_made_says_what_is_wrong() {
    let w = open_world("screen-click-bad").await;
    w.shot().await;
    for (args, want) in [
        (json!({"action": "click", "id": 999}), "沒有編號 999"),
        (
            json!({"action": "click", "name": "nothing here"}),
            "先在那個視窗 scroll 再找",
        ),
        (json!({"action": "click", "name": "e"}), "有好幾個"),
        (json!({"action": "click"}), "id、name 或 x 和 y"),
        (json!({"action": "click", "x": 5000, "y": 5}), "不在畫面上"),
        (json!({"action": "dance"}), "參數 action"),
    ] {
        let out = w.call(args).await;
        assert!(
            out.is_error && out.text.contains(want),
            "{want}: {}",
            out.text
        );
    }
    assert!(w.fake.acts().is_empty());
}

#[tokio::test]
async fn typing_goes_into_the_named_field_or_to_the_front_program() {
    let w = open_world("screen-type").await;
    let first = w.shot().await;
    let out = w
        .call(json!({"action": "type", "id": num(&first.text, "Display"), "text": "12"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(w.fake.typed("disp"), "12");
    // the action answers in words; the next look shows what was typed (#538)
    assert!(out.text.contains("Display"), "{}", out.text);
    let after = w.shot().await;
    assert!(after.text.contains("12"), "{}", after.text);
    w.call(json!({"action": "type", "text": "+3"})).await;
    assert_eq!(w.fake.typed("disp"), "12+3");
    let none = w.call(json!({"action": "type"})).await;
    assert!(none.is_error);
}

// FR-scr-6
#[tokio::test]
async fn keys_and_typing_without_a_field_go_only_to_the_program_that_was_in_front_when_it_looked() {
    let w = open_world("screen-front").await;
    let early = w.call(json!({"action": "key", "key": "ctrl+s"})).await;
    assert!(
        early.is_error && early.text.contains("還沒有截過圖"),
        "{}",
        early.text
    );
    w.shot().await;
    // the user switches to another window
    w.fake.show("files");
    for args in [
        json!({"action": "type", "text": "x"}),
        json!({"action": "key", "key": "ctrl+s"}),
    ] {
        let out = w.call(args).await;
        assert!(out.is_error, "{}", out.text);
        assert!(
            out.text
                .contains("沒有按：現在最前面的是 files，不是截圖時的 calc"),
            "{}",
            out.text
        );
    }
    assert!(w.fake.acts().is_empty());
    w.shot().await;
    let ok = w.call(json!({"action": "key", "key": "ctrl+s"})).await;
    assert!(!ok.is_error, "{}", ok.text);
    assert!(matches!(w.fake.acts().as_slice(), [Act::Key { combo }] if combo == "ctrl+s"));
}

#[tokio::test]
async fn scrolling_dragging_and_opening_a_program() {
    let w = open_world("screen-more").await;
    w.shot().await;
    w.call(json!({"action": "scroll", "direction": "up", "amount": 50}))
        .await;
    w.call(json!({"action": "scroll"})).await;
    w.call(json!({"action": "drag", "name": "1", "to_name": "2"}))
        .await;
    let acts = w.fake.acts();
    assert!(
        matches!(acts[0], Act::Scroll { lines: -20, .. }),
        "{acts:?}"
    );
    assert!(matches!(acts[1], Act::Scroll { lines: 3, .. }));
    assert!(matches!(
        acts[2],
        Act::Drag {
            from: (50, 100),
            to: (120, 100)
        }
    ));
    let opened = w.call(json!({"action": "open_app", "app": "files"})).await;
    assert!(
        !opened.is_error && opened.text.contains("files"),
        "{}",
        opened.text
    );
    assert!(
        opened.text.contains("最前面的程式：files"),
        "{}",
        opened.text
    );
    let missing = w.call(json!({"action": "open_app", "app": "nope"})).await;
    assert!(missing.is_error, "{}", missing.text);
    assert!(w.call(json!({"action": "open_app"})).await.is_error);
}

#[tokio::test]
async fn a_region_is_enlarged_and_asked_about_as_looking() {
    let w = world("screen-zoom").await;
    let out = w
        .call(json!({"action": "zoom", "x": 0, "y": 0, "w": 100, "h": 50, "scale": 3}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    // 100x50 shown pixels on a 1280-wide screen (scale 1.0), three times larger
    let (zw, zh, _) = decode(&file_of(&w, &out).await);
    assert_eq!((zw, zh), (300, 150));
    assert_eq!(w.judge.args()[0]["action"], "look");
    let big = w
        .call(json!({"action": "zoom", "x": 0, "y": 0, "w": 100, "h": 50, "scale": 99}))
        .await;
    assert_eq!(decode(&file_of(&w, &big).await).0, 400);
    // omitting w/h falls back to a default 320x240 crop starting at (x, y)
    let def = w.call(json!({"action": "zoom", "x": 10, "y": 10})).await;
    assert!(!def.is_error, "{}", def.text);
    assert!(w.call(json!({"action": "zoom", "x": 0})).await.is_error);
    assert!(
        w.call(json!({"action": "zoom", "x": 5000, "y": 5000, "w": 10, "h": 10}))
            .await
            .is_error
    );
}

#[tokio::test]
async fn open_app_with_a_file_passes_its_absolute_path_after_the_gate_allows_reading_it() {
    let w = world("screen-open-file").await;
    let out = w
        .call(json!({"action": "open_app", "app": "files", "file": "/srv/notes/a.docx"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let acts = w.fake.acts();
    assert!(
        matches!(acts.last(), Some(Act::OpenApp { file: Some(f), .. }) if f == "/srv/notes/a.docx"),
        "{acts:?}"
    );
    let asked = w.judge.asked.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(
        asked
            .iter()
            .any(|c| c.tool == "read_file" && c.args["path"] == "/srv/notes/a.docx")
    );
}

#[tokio::test]
async fn open_app_does_not_open_a_file_the_gate_refuses_to_let_the_bot_read() {
    let w = world("screen-open-file-deny").await;
    *w.judge.deny.lock().unwrap_or_else(PoisonError::into_inner) = Some("no".to_owned());
    let before = w.fake.acts().len();
    let out = w
        .call(json!({"action": "open_app", "app": "files", "file": "~/.ssh/id_rsa"}))
        .await;
    assert!(out.is_error, "{}", out.text);
    assert_eq!(w.fake.acts().len(), before);
}

#[tokio::test]
async fn open_app_gives_a_web_address_to_the_program_as_it_is_and_reads_a_file_address_as_a_path() {
    let w = world("screen-open-url").await;
    let out = w
        .call(json!({"action": "open_app", "app": "files", "file": "https://example.com/a?b=1"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        matches!(w.fake.acts().last(), Some(Act::OpenApp { file: Some(f), .. }) if f == "https://example.com/a?b=1")
    );
    let out = w
        .call(json!({"action": "open_app", "app": "files", "file": "file:///srv/notes/a.html"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        matches!(w.fake.acts().last(), Some(Act::OpenApp { file: Some(f), .. }) if f == "/srv/notes/a.html")
    );
}

#[tokio::test]
async fn a_scroll_that_names_nothing_turns_the_wheel_in_the_window_in_front_not_the_screen_middle()
{
    let scene = r#"{"width": 1280, "height": 720, "start": "web", "screens": {
        "web": {"program": "chromium", "title": "Page", "elements": [
            {"key": "frame", "role": "frame", "name": "Page", "rect": [800, 0, 480, 720]},
            {"key": "link", "role": "link", "name": "x", "rect": [820, 20, 50, 20]}]}}}"#;
    let fake = anybot_screen::test_support::FakeScreen::new(scene);
    let screen = anybot_screen::Screen::new(
        std::sync::Arc::new(fake.clone()),
        std::sync::Arc::new(anybot_tools::test_support::AllowAll),
    )
    .with_settle(std::time::Duration::ZERO);
    let check: std::sync::Arc<dyn anybot_tools::PermitCheck> =
        std::sync::Arc::new(anybot_tools::test_support::AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let s = anybot_tools::test_support::setup("screen-scroll-spot", 0).await;
    let (ctx, _stop) = s.ctx("c1");
    let out = tool.run(json!({"action": "scroll"}), ctx).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        matches!(
            fake.acts().as_slice(),
            [Act::Scroll {
                at: (1040, 360),
                ..
            }]
        ),
        "{:?}",
        fake.acts()
    );
}

// FR-scr-12
#[tokio::test]
async fn a_name_a_program_fills_in_after_its_picture_is_drawn_is_found_by_reading_again() {
    let w = open_world("screen-late-name").await;
    w.shot().await;
    // the elements change and not one pixel does: the kept look does not have the name, a new reading does
    w.fake.rename("b2", "Late arrival");
    let out = w
        .call(json!({"action": "click", "name": "Late arrival"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let clicked = w
        .fake
        .acts()
        .into_iter()
        .any(|a| matches!(a, Act::Click { element: Some(e), .. } if e.key == "b2"));
    assert!(clicked);
    // a name that is nowhere is still refused after the second reading
    let out = w.call(json!({"action": "click", "name": "Nowhere"})).await;
    assert!(out.is_error);
}

// FR-scr-12
#[tokio::test]
async fn a_number_from_a_look_before_the_screen_changed_does_not_click_what_is_there_now() {
    let w = open_world("screen-stale-number").await;
    let first = w.shot().await;
    let one = num(&first.text, "1");
    // someone else brings the files window up: where "1" was, something else is now
    w.fake.show("files");
    let out = w.call(json!({"action": "click", "id": one})).await;
    assert!(out.is_error, "{}", out.text);
    assert!(w.fake.acts().is_empty());
    // back on the calculator, a fresh look's number lands on the button
    w.fake.show("calc");
    let look = w.shot().await;
    let one = num(&look.text, "1");
    let out = w.call(json!({"action": "click", "id": one})).await;
    assert!(!out.is_error, "{}", out.text);
    let hit = w
        .fake
        .acts()
        .into_iter()
        .any(|a| matches!(a, Act::Click { element: Some(e), .. } if e.key == "b1"));
    assert!(hit);
}

// FR-scr-5
#[tokio::test]
async fn text_that_did_not_get_into_its_field_is_told_by_the_action_as_a_failure() {
    let w = open_world("screen-typed-check").await;
    let first = w.shot().await;
    let disp = num(&first.text, "Display");
    // English and Chinese that get in: nothing is said, and the field's new content is told with its number
    for text in ["ming@example.test", "王小明"] {
        let out = w
            .call(json!({"action": "type", "id": disp, "text": text}))
            .await;
        assert!(
            !out.is_error
                && out
                    .text
                    .contains(&format!("[{disp}] Display 內容：「{text}」")),
            "{}",
            out.text
        );
    }
    // a field's old text is replaced; append keeps it
    assert_eq!(w.fake.typed("disp"), "王小明");
    let out = w
        .call(json!({"action": "type", "id": disp, "text": "!", "append": true}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(w.fake.typed("disp"), "王小明!");
    // keys that do not get in: the action itself says so, and counts as failed
    w.fake.set_deaf(true);
    let out = w
        .call(json!({"action": "type", "id": disp, "text": "陳大文"}))
        .await;
    assert!(
        out.is_error && out.text.contains("陳大文") && out.text.contains("沒有進到欄位"),
        "{}",
        out.text
    );
    // told once
    assert!(!w.shot().await.is_error);
}

// FR-scr-10
#[tokio::test]
async fn anybots_own_page_in_a_browser_is_not_clicked_or_typed_into() {
    let w = open_world("screen-own-page").await;
    w.fake.show("anybot");
    let look = w.shot().await;
    let save = num(&look.text, "Save");
    let click = w.call(json!({"action": "click", "id": save})).await;
    w.shot().await;
    let keys = w.call(json!({"action": "key", "key": "Return"})).await;
    for out in [click, keys] {
        assert!(
            out.is_error && out.text.contains("AnyBot 自己的視窗"),
            "{}",
            out.text
        );
    }
    assert!(w.fake.acts().is_empty());
}

#[tokio::test]
async fn a_number_before_any_look_is_not_acted_on() {
    for args in [
        json!({"action": "click", "id": 3}),
        json!({"action": "type", "id": 2, "text": "x"}),
        json!({"action": "drag", "name": "1", "to_id": 4}),
        json!({"action": "batch", "steps": [{"action": "click", "id": 3}, {"action": "key", "key": "Enter"}]}),
    ] {
        let w = open_world("screen-no-look-id").await;
        // nothing is done, and the look the Bot needs comes back with it at once (#585)
        let out = w.call(args).await;
        assert!(
            out.is_error && out.text.contains("編號是猜的") && out.text.contains("「1」"),
            "{}",
            out.text
        );
        assert!(w.fake.acts().is_empty());
        // after that look the number is the list's
        let one = num(&out.text, "1");
        let ok = w.call(json!({"action": "click", "id": one})).await;
        assert!(!ok.is_error, "{}", ok.text);
    }
}

#[tokio::test]
async fn a_zoom_also_tells_a_model_without_eyes_what_is_in_the_region() {
    let w = open_world("screen-zoom-words").await;
    // b1 is shown 60x40 at (40,80) in the middle
    let here = w
        .call(json!({"action": "zoom", "x": 0, "y": 50, "w": 100, "h": 60}))
        .await;
    assert!(!here.is_error, "{}", here.text);
    assert!(
        here.text.contains("可以操作的元件") && here.text.contains("「1」"),
        "{}",
        here.text
    );
    let empty = w
        .call(json!({"action": "zoom", "x": 0, "y": 0, "w": 100, "h": 30}))
        .await;
    assert!(
        empty.text.contains("這一塊裡沒有可以操作的元件"),
        "{}",
        empty.text
    );
}

#[tokio::test]
async fn scroll_supports_left_and_right_horizontal_directions() {
    let w = open_world("screen-scroll-horiz").await;
    let left = w
        .call(json!({"action": "scroll", "direction": "left", "amount": 4}))
        .await;
    assert!(
        !left.is_error && left.text.contains("往左捲了 4 格"),
        "{}",
        left.text
    );
    let right = w
        .call(json!({"action": "scroll", "direction": "right", "amount": 2}))
        .await;
    assert!(
        !right.is_error && right.text.contains("往右捲了 2 格"),
        "{}",
        right.text
    );
    let acts = w.fake.acts();
    assert!(matches!(acts[0], Act::ScrollHorizontal { lines: -4, .. }));
    assert!(matches!(acts[1], Act::ScrollHorizontal { lines: 2, .. }));
}
