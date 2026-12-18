//! Covering what must not be seen, and what the gate is told.

use serde_json::json;

use crate::support::{decode, file_of, num, open_world, world};

// FR-scr-4, NFR-scr-4
#[tokio::test]
async fn a_card_number_and_a_code_are_covered_in_the_text_and_in_the_picture() {
    let w = open_world("screen-mask").await;
    w.fake.show("card");
    let out = w.shot().await;
    assert!(
        !out.text.contains("4111") && !out.text.contains("482913"),
        "{}",
        out.text
    );
    assert!(out.text.contains("████"), "{}", out.text);
    assert!(out.text.contains("驗證碼"), "{}", out.text);
    // the number's box (20,20,400,30) and the code's (130,80,100,30), shown at 1280 of 1280
    let (pw, _, px) = decode(&file_of(&w, &out).await);
    // (the picture with its numbers drawn may be a JPEG: black is "nearly black")
    let dark = |x: usize, y: usize| {
        px[(y * pw + x) * 4..(y * pw + x) * 4 + 3]
            .iter()
            .all(|c| *c < 16)
    };
    assert!(dark(100, 30));
    assert!(dark(160, 90));
    assert!(!dark(500, 300));
}

// FR-scr-4
#[tokio::test]
async fn a_zoom_covers_them_too() {
    let w = open_world("screen-mask-zoom").await;
    w.fake.show("card");
    let out = w
        .call(json!({"action": "zoom", "x": 0, "y": 0, "w": 400, "h": 100, "scale": 1}))
        .await;
    let (zw, _, px) = decode(&file_of(&w, &out).await);
    assert_eq!(&px[(25 * zw + 120) * 4..(25 * zw + 120) * 4 + 3], [0, 0, 0]);
}

// FR-scr-10
#[tokio::test]
async fn the_gate_is_told_the_program_the_window_title_and_the_text_on_the_button() {
    let w = world("screen-facts").await;
    w.shot().await;
    w.call(json!({"action": "click", "name": "Open files"}))
        .await;
    let asked = w.judge.args();
    assert_eq!(
        asked[0],
        json!({"action": "look", "judged": true, "app": "calc", "title": "Calculator", "text": ""})
    );
    assert_eq!(
        asked[1],
        json!({"action": "operate", "judged": true, "app": "calc", "title": "Calculator", "text": "Open files"})
    );
}

// FR-scr-12
#[tokio::test]
async fn a_click_by_point_is_judged_by_what_is_there_now_not_by_the_last_look() {
    let w = world("screen-point").await;
    let first = w.shot().await;
    assert!(num(&first.text, "Open files") > 0);
    // the window changes after the Bot looked: the Pay button is now where the calculator was
    w.fake.show("shop");
    // Pay now is (20,20,160,40): its middle (100,40) is (80,32) as the Bot sees it. The point was chosen from the
    // picture of the calculator: it is refused (INV-screen-4), and nothing is done
    let held = w.call(json!({"action": "click", "x": 80, "y": 32})).await;
    assert!(
        held.is_error && held.text.contains("畫面變了"),
        "{}",
        held.text
    );
    assert!(w.fake.acts().is_empty());
    // once the Bot has looked again, the point is judged by what is there
    w.shot().await;
    w.call(json!({"action": "click", "x": 80, "y": 32})).await;
    let last = w.judge.args().pop().unwrap_or_default();
    assert_eq!(last["text"], "Pay now");
    assert_eq!(last["app"], "shop");
    assert_eq!(w.fake.acts().len(), 1);
}

#[tokio::test]
async fn what_the_gate_refuses_is_not_done_and_its_reason_reaches_the_bot() {
    let w = world("screen-deny").await;
    *w.judge
        .deny
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some("不准".into());
    assert!(w.shot().await.is_error);
    let out = w.call(json!({"action": "click", "x": 40, "y": 80})).await;
    assert!(out.is_error && out.text.contains("不准"), "{}", out.text);
    assert!(w.fake.acts().is_empty());
}

// FR-scr-4
#[tokio::test]
async fn the_cover_can_be_turned_off_in_the_settings() {
    let w = open_world("screen-mask-off").await;
    let off = w
        .setup
        .db
        .set_setting(
            "screen.mask_sensitive",
            anybot_store::Target::System,
            json!(false),
            "test",
        )
        .await;
    assert!(off.is_ok());
    w.fake.show("card");
    let out = w.shot().await;
    assert!(out.text.contains("4111 1111 1111 1111"), "{}", out.text);
}
