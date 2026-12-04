//! The actions: what reaches the screen and what the Bot is told when it cannot.

use anybot_screen::Act;
use serde_json::json;

use crate::support::{decode, file_of, num, open_world, world};

#[tokio::test]
async fn a_click_by_number_by_name_and_by_point_lands_on_the_same_element() {
    let w = open_world("screen-click").await;
    let first = w.shot().await;
    let one = num(&first.text, "1");
    w.call(json!({"action": "click", "id": one})).await;
    w.call(json!({"action": "click", "name": "1"})).await;
    // b1 is at (20,80) 60x40 on a 1280 wide screen shown at 1024: its middle is (40,80)
    w.call(json!({"action": "click", "x": 40, "y": 80})).await;
    let acts = w.fake.acts();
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
            "找不到字是",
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
    assert!(
        out.text.contains("Display") && out.text.contains("12"),
        "{}",
        out.text
    );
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
        json!({"action": "key", "key": "ctrl+s"}),
        json!({"action": "type", "text": "x"}),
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
    // 100x50 shown pixels are 125x63 of the screen, three times larger
    let (zw, zh, _) = decode(&file_of(&w, &out).await);
    assert_eq!((zw, zh), (375, 189));
    assert_eq!(w.judge.args()[0]["action"], "look");
    let big = w
        .call(json!({"action": "zoom", "x": 0, "y": 0, "w": 100, "h": 50, "scale": 99}))
        .await;
    assert_eq!(decode(&file_of(&w, &big).await).0, 500);
    assert!(w.call(json!({"action": "zoom", "x": 0})).await.is_error);
    assert!(
        w.call(json!({"action": "zoom", "x": 5000, "y": 5000, "w": 10, "h": 10}))
            .await
            .is_error
    );
}

// FR-thr-4
#[tokio::test]
async fn a_screen_in_use_by_another_conversation_is_not_taken_but_looking_is_free() {
    let w = open_world("screen-lease").await;
    w.shot().await;
    let first = w.call(json!({"action": "click", "name": "Ready"})).await;
    assert!(!first.is_error, "{}", first.text);
    // the same conversation goes on
    assert!(
        !w.call(json!({"action": "click", "name": "Ready"}))
            .await
            .is_error
    );
    let other = w
        .setup
        .db
        .create_bot(anybot_store::NewBot {
            name: "第二個".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("第二個"),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .map_or(0, |b| b.id);
    let thread = w
        .setup
        .db
        .thread_for_bot(other)
        .await
        .ok()
        .flatten()
        .map_or(0, |t| t.id);
    let looked = w
        .call_as(other, thread, json!({"action": "screenshot"}))
        .await;
    assert!(!looked.is_error, "{}", looked.text);
    let blocked = w
        .call_as(other, thread, json!({"action": "click", "name": "Ready"}))
        .await;
    assert!(
        blocked.is_error && blocked.text.contains("螢幕由 測試 使用中"),
        "{}",
        blocked.text
    );
    assert_eq!(w.fake.acts().len(), 2);
}

// FR-thr-4
#[tokio::test]
async fn the_screen_is_free_again_once_the_other_conversation_has_been_quiet_long_enough() {
    let mut w = open_world("screen-lease-over").await;
    w.screen = w.screen.clone().with_lease(std::time::Duration::ZERO);
    w.rewire();
    w.shot().await;
    assert!(
        !w.call(json!({"action": "click", "name": "Ready"}))
            .await
            .is_error
    );
    let other = w
        .setup
        .db
        .create_bot(anybot_store::NewBot {
            name: "第二個".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("第二個"),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .map_or(0, |b| b.id);
    let thread = w
        .setup
        .db
        .thread_for_bot(other)
        .await
        .ok()
        .flatten()
        .map_or(0, |t| t.id);
    w.call_as(other, thread, json!({"action": "screenshot"}))
        .await;
    let out = w
        .call_as(other, thread, json!({"action": "click", "name": "Ready"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
}
