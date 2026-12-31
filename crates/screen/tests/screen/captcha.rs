//! A code only a person may read (#585): the Bot is told to hand it over, cannot see it and cannot type it.

use serde_json::json;

use crate::support::{decode, file_of, num, open_world};

// FR-scr-4, FR-scr-16
#[tokio::test]
async fn a_picture_code_is_covered_told_to_be_handed_over_and_never_typed_by_the_bot() {
    let w = open_world("screen-captcha").await;
    w.fake.show("code");
    let look = w.shot().await;
    assert!(!look.is_error, "{}", look.text);
    let field = num(&look.text, "驗證碼");
    assert!(
        look.text.contains("hand_over_computer") && look.text.contains(&format!("[{field}]")),
        "{}",
        look.text
    );
    // the picture the model gets has the code black: the canvas is at (20,80) 220x70 of 1280x720
    let (pw, _, px) = decode(&file_of(&w, &look).await);
    let scale = 1280.0 / pw as f64;
    let at = |x: f64, y: f64| ((y / scale) as usize * pw + (x / scale) as usize) * 4;
    let i = at(200.0, 140.0);
    assert!(
        px[i] < 40 && px[i + 1] < 40 && px[i + 2] < 40,
        "{:?}",
        &px[i..i + 3]
    );
    // typing into its field, by number, by name, or into whatever has the focus, is refused and nothing is sent
    for args in [
        json!({"action": "type", "id": field, "text": "4206"}),
        json!({"action": "type", "name": "驗證碼", "text": "4206"}),
        json!({"action": "type", "text": "4206"}),
        json!({"action": "batch", "steps": [
            {"action": "type", "id": field, "text": "4206"},
            {"action": "click", "name": "送出"}
        ]}),
    ] {
        w.shot().await;
        let out = w.call(args).await;
        assert!(
            out.is_error && out.text.contains("hand_over_computer"),
            "{}",
            out.text
        );
    }
    assert!(w.fake.typed("answer").is_empty());
    assert!(w.fake.acts().is_empty(), "{:?}", w.fake.acts());
}

// FR-scr-4
#[tokio::test]
async fn a_screen_without_a_picture_code_says_nothing_of_one_and_types_as_usual() {
    let w = open_world("screen-no-captcha").await;
    w.fake.show("files");
    let look = w.shot().await;
    assert!(!look.text.contains("hand_over_computer"), "{}", look.text);
    let search = num(&look.text, "Search");
    let out = w
        .call(json!({"action": "type", "id": search, "text": "report"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(w.fake.typed("search"), "report");
}
