//! #697: every step on the screen comes back with the picture after it, numbered, for a model that sees; a model that
//! cannot see keeps the words it was always given.

use serde_json::json;

use crate::support::{decode, file_of, num, open_world};

fn picture_name(out: &anybot_tools::ToolOutput) -> String {
    out.detail
        .as_ref()
        .and_then(|d| d["file"]["name"].as_str())
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn a_step_answers_a_model_that_sees_with_the_picture_after_it_and_the_whole_list() {
    let w = open_world("screen-observe").await;
    let first = w.shot().await;
    let one = num(&first.text, "1");
    for args in [
        json!({"action": "click", "id": one}),
        json!({"action": "type", "name": "Display", "text": "12"}),
        json!({"action": "key", "key": "Return"}),
        json!({"action": "scroll", "direction": "down"}),
        json!({"action": "hover", "name": "2"}),
        json!({"action": "wait", "text": "Ready"}),
        json!({"action": "batch", "steps": [
            {"action": "click", "name": "2"}, {"action": "click", "name": "+"}
        ]}),
    ] {
        let out = w.call_seeing(args.clone()).await;
        assert!(!out.is_error, "{args}: {}", out.text);
        assert!(
            picture_name(&out).contains("-act."),
            "{args}: {:?}",
            out.detail
        );
        // the picture is the look the step took, drawn on, at the size the model gets
        let (pw, ph, _) = decode(&file_of(&w, &out).await);
        assert!(pw > 0 && pw <= 1280 && ph > 0, "{args}");
        assert!(out.text.contains("「Display」"), "{args}: {}", out.text);
    }
}

#[tokio::test]
async fn the_picture_is_the_look_the_step_took_and_not_a_second_one() {
    let w = open_world("screen-observe-cost").await;
    w.shot().await;
    let count = |seeing: bool| {
        let w = &w;
        async move {
            let before = w.fake.looks();
            // another button each time: the same click on a screen that did not change is not sent
            let args = json!({"action": "click", "name": if seeing { "2" } else { "1" }});
            if seeing {
                w.call_seeing(args).await;
            } else {
                w.call(args).await;
            }
            w.fake.looks() - before
        }
    };
    let blind = count(false).await;
    assert_eq!(count(true).await, blind);
}

#[tokio::test]
async fn a_model_that_cannot_see_keeps_the_words_alone() {
    let w = open_world("screen-observe-blind").await;
    w.shot().await;
    let out = w.call(json!({"action": "click", "name": "1"})).await;
    assert!(out.detail.is_none(), "{:?}", out.detail);
    // only what changed, not the whole list again
    assert!(!out.text.contains("「Open files」"), "{}", out.text);
}
