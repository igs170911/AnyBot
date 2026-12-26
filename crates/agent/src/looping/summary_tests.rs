//! Tests of the summary (#293): its fixed format, asking again when it is too
//! short, and telling the model the details can still be looked up.

use std::sync::Arc;

use anybot_provider::{Part, Request, Role};
use anybot_store::{BotModel, Event};
use serde_json::json;

use super::{Style, summarize};
use crate::meter::Meter;
use crate::prompt::{Files, Replay, build_messages_with};
use crate::test_support::scripted::{Reply, Scripted};
use crate::test_support::{ev, temp_db};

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
    let text = crate::summary_words::SUMMARY_SYSTEM;
    let at: Vec<usize> = headings.iter().map(|h| text.find(h).unwrap()).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
    assert!(text.contains("它是權威"));
}

fn model(name: &str) -> BotModel {
    BotModel {
        rank: 0,
        provider_id: 1,
        model: name.into(),
        thinking: "auto".into(),
    }
}

#[tokio::test]
async fn work_on_a_project_is_summed_up_in_its_own_longer_format_unless_the_model_reads_little() {
    let gw = Scripted::new(|_: &Request| Reply::text(&"摘".repeat(600)));
    let meter = Meter::new(temp_db("summary-code"), gw.clone(), "summary", None);
    // long enough to be written in parts and put together
    let text = "讀了 src/a.rs\n".repeat(5_000);
    let (got, _) = summarize(&meter, &[model("m")], Style::of(true, 200_000), &text).await;
    assert!(got.is_ok());
    let asked = gw.requests();
    assert!(asked.len() > 1);
    for r in &asked {
        let how = r.messages[0].text_joined();
        for part in ["規矩", "讀過的程式", "改過的檔案", "跑過的檢查", "下一步"]
        {
            assert!(how.contains(part), "{part}");
        }
        assert_eq!(r.max_tokens, Some(4_000));
    }
    assert_eq!(Style::of(true, 16_000), Style::of(false, 16_000));
}

/// The summary of `text` by a model that answers `first` characters and, when asked again, `second`.
async fn written(first: usize, second: usize, text: &str) -> (Option<String>, Arc<Scripted>) {
    let gw = Scripted::new(move |r: &Request| {
        let n = if r.messages.len() > 2 { second } else { first };
        Reply::text(&"摘".repeat(n))
    });
    let meter = Meter::new(temp_db("summary-short"), gw.clone(), "summary", None);
    let (got, _) = summarize(&meter, &[model("m")], Style::of(false, 200_000), text).await;
    (got.ok(), gw)
}

#[tokio::test]
async fn a_summary_too_short_is_asked_for_again_then_fails() {
    let long = "對話".repeat(1_500);
    let (got, gw) = written(100, 600, &long).await;
    assert_eq!(got.unwrap().chars().count(), 600);
    let again = gw.requests().pop().unwrap();
    assert!(
        again
            .messages
            .last()
            .unwrap()
            .text_joined()
            .contains("太短（100 字）")
    );
    let (got, _) = written(100, 100, &long).await;
    assert!(got.is_none(), "still too short: failed, the turn notes it");
    // a short conversation may have a short summary
    let (got, _) = written(100, 100, "短短的對話").await;
    assert_eq!(got.unwrap().chars().count(), 100);
}

// INV-ctx-13
#[tokio::test]
async fn another_model_of_the_bot_writes_the_summary_when_the_first_cannot() {
    let gw = Scripted::new(|r: &Request| match r.model.as_str() {
        "short" => Reply::text(&"短".repeat(if r.messages.len() > 2 { 90 } else { 40 })),
        "good" => Reply::text(&"摘".repeat(600)),
        _ => Reply::fail(anybot_provider::ErrorKind::Other),
    });
    let meter = Meter::new(temp_db("summary-next"), gw.clone(), "summary", None);
    let long = "對話".repeat(1_500);
    let style = Style::of(false, 200_000);
    let models = ["short", "bad", "good"].map(model);
    let (got, _) = summarize(&meter, &models, style, &long).await;
    assert_eq!(got.unwrap(), "摘".repeat(600));
    // none can: the first one's reason, and the longest of what was written
    let (got, _) = summarize(&meter, &models[..2], style, &long).await;
    let failed = got.unwrap_err();
    assert!(failed.error.message.contains("too short"), "{failed:?}");
    assert_eq!(failed.short.unwrap(), "短".repeat(90));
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
