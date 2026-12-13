//! Tests of the summary (#293): its fixed format, asking again when it is too
//! short, and telling the model the details can still be looked up.

use std::sync::Arc;

use anybot_provider::{Part, Request, Role};
use anybot_store::Event;
use serde_json::json;

use super::summarize_with_usage;
use crate::Gateway;
use crate::prompt::{Files, Replay, build_messages_with};
use crate::test_support::ev;
use crate::test_support::scripted::{Reply, Scripted};

#[test]
fn the_summary_format_has_every_heading_in_order() {
    let headings = [
        "目標：",
        "已經做完的：",
        "做了哪些決定：",
        "動過哪些檔案：",
        "卡住過的錯誤和怎麼解的：",
        "現在正在做什麼：",
        "下一步（附上使用者說過的原話）：",
        "還沒做完的：",
    ];
    let text = crate::words::SUMMARY_SYSTEM;
    let at: Vec<usize> = headings.iter().map(|h| text.find(h).unwrap()).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
    assert!(text.contains("它是權威"));
}

/// A summary model that answers `first` and, when asked again, `second`.
fn model(first: usize, second: usize) -> Arc<Scripted> {
    Scripted::new(move |r: &Request| {
        let n = if r.messages.len() > 2 { second } else { first };
        Reply::text(&"摘".repeat(n))
    })
}

#[tokio::test]
async fn a_summary_too_short_is_asked_for_again_then_fails() {
    let long = "對話".repeat(1_500);
    let gw = model(100, 600);
    let got = summarize_with_usage(gw.clone(), 1, "m".into(), long.clone()).await;
    assert_eq!(got.unwrap().0.chars().count(), 600);
    let again = gw.requests().pop().unwrap();
    assert!(
        again
            .messages
            .last()
            .unwrap()
            .text_joined()
            .contains("太短（100 字）")
    );
    let got = summarize_with_usage(model(100, 100) as Arc<dyn Gateway>, 1, "m".into(), long).await;
    assert!(got.is_err(), "still too short: failed, the turn notes it");
    // a short conversation may have a short summary
    let got = summarize_with_usage(model(100, 100), 1, "m".into(), "短短的對話".into()).await;
    assert_eq!(got.unwrap().0.chars().count(), 100);
}

#[test]
fn after_a_summary_the_model_learns_the_details_can_be_looked_up() {
    let at = |seq: u64, kind: &str, body: serde_json::Value| Event {
        seq,
        at_ms: 0,
        data: ev(1, None, kind, &body),
    };
    let events = vec![
        at(1, "chat.user", json!({ "text": "舊" })),
        at(2, "chat.user", json!({ "text": "新" })),
        at(
            3,
            "context.summary",
            json!({ "text": "目標：…", "keep_from_seq": 2 }),
        ),
    ];
    let text = |search: bool| {
        let replay = Replay {
            search,
            ..Replay::default()
        };
        let m = build_messages_with("", &events, &Files::new(), replay);
        match &m[1].content[0] {
            Part::Text(t) => t.clone(),
            _ => String::new(),
        }
    };
    assert!(text(true).contains("activity_search"));
    assert!(!text(false).contains("activity_search"));
    assert_eq!(Role::User, Role::User);
}
