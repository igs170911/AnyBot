//! Tests of what keeps the prompt cacheable (#293): a system message that
//! never changes, the date with the user's messages.

use serde_json::json;

use anybot_provider::Role;
use anybot_store::Event;

use crate::prompt::{Files, Replay, build_messages_with};
use crate::test_support::ev;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, results_in};

const DAY: i64 = 86_400_000;

fn user(seq: u64, at_ms: i64, text: &str) -> Event {
    Event {
        seq,
        at_ms,
        data: ev(1, None, "chat.user", &json!({ "text": text })),
    }
}

// FR-loop-1
#[test]
fn the_date_is_said_with_the_first_message_and_again_on_a_new_day() {
    let t0 = 1_796_256_000_000; // 2026-12-03 00:00 UTC
    let events = vec![
        user(1, t0 + 1_000, "一"),
        user(2, t0 + 2_000, "二"),
        user(3, t0 + DAY, "三"),
    ];
    let replay = Replay {
        dated: Some(anybot_core::Zone::UTC),
        ..Replay::default()
    };
    let m = build_messages_with("", &events, &Files::new(), replay);
    let text = m[1].text_joined();
    assert_eq!(text.matches("【環境】").count(), 2, "{text}");
    assert!(text.contains("2026-12-03") && text.contains("2026-12-04"));
    assert!(text.contains("週四 00:00") && text.contains("週五 00:00"));
    assert!(!m[0].text_joined().contains("【環境】"));
}

#[test]
fn the_clock_updates_across_minutes_on_the_same_day() {
    let t0 = 1_796_256_000_000; // 2026-12-03 00:00 UTC
    let events = vec![
        user(1, t0 + 1_000, "早安"),
        user(2, t0 + 15 * 60_000, "十五分鐘後"),
    ];
    let replay = Replay {
        dated: Some(anybot_core::Zone::UTC),
        ..Replay::default()
    };
    let m = build_messages_with("", &events, &Files::new(), replay);
    let text = m[1].text_joined();
    assert!(text.contains("00:00") && text.contains("00:15"), "{text}");
}

#[tokio::test]
async fn two_steps_of_a_conversation_send_the_same_beginning() {
    let rule = |r: &anybot_provider::Request| match results_in(r) {
        0 => Reply::calls(&[("c", "look", json!({}))]),
        _ => Reply::text("好"),
    };
    let l = lp("cache-prefix", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let steps = l.gw.steps();
    let (a, b) = (&steps[0], &steps[1]);
    assert_eq!(a.messages[0].role, Role::System);
    assert_eq!(
        a.messages[0], b.messages[0],
        "the system message is the same"
    );
    assert_eq!(
        a.messages[..],
        b.messages[..a.messages.len()],
        "the second only adds"
    );
    assert_eq!(a.tools, b.tools);
}

// FR-skill-11
#[test]
fn the_skill_list_is_the_last_part_of_the_system_message_and_never_changes() {
    let events = vec![user(1, 1_000, "一")];
    let list = "pdf: 處理 PDF\nxlsx: 做試算表";
    let build = || {
        let replay = Replay {
            skills: Some(list),
            ..Replay::default()
        };
        build_messages_with("你是助理", &events, &Files::new(), replay)
    };
    let system = build()[0].text_joined();
    assert!(system.ends_with(list), "{system}");
    assert!(system.find("你是助理") < system.find("【你會的技能】"));
    assert_eq!(system, build()[0].text_joined());
    let none = build_messages_with("你是助理", &events, &Files::new(), Replay::default());
    assert!(!none[0].text_joined().contains("技能"));
}

// FR-skill-14, FR-chat-6
#[test]
fn a_slash_and_a_skill_name_becomes_the_instruction_to_read_that_skill() {
    let events = vec![
        user(1, 1_000, "/XLSX 把這份轉成表格"),
        user(2, 2_000, "/etc/hosts 是什麼"),
        user(3, 3_000, "/pdf"),
    ];
    let replay = Replay {
        skills: Some("pdf: 處理 PDF\nxlsx: 做試算表"),
        ..Replay::default()
    };
    let m = build_messages_with("", &events, &Files::new(), replay);
    let text = m[1].text_joined();
    assert!(
        text.contains("use_skill") && text.contains("「xlsx」"),
        "{text}"
    );
    assert!(text.contains("使用者要做的事：把這份轉成表格"));
    assert!(
        text.contains("/etc/hosts 是什麼"),
        "not a skill: left as typed"
    );
    assert!(text.contains("「pdf」") && !text.contains("/pdf"));
    // a Bot that does not know the skill sees the words as typed
    let none = build_messages_with("", &events, &Files::new(), Replay::default());
    assert!(none[1].text_joined().contains("/XLSX 把這份轉成表格"));
}

// a manual skill is not in the list the model reads, but /name still works
#[test]
fn a_manual_skill_is_not_shown_in_the_prompt_but_a_slash_reaches_it() {
    let index = format!("pdf: 處理 PDF\n{}\nplan: 先規劃", anybot_tools::MANUAL_MARK);
    let replay = Replay {
        skills: Some(&index),
        ..Replay::default()
    };
    let m = build_messages_with("", &[user(1, 1_000, "/plan 搬家")], &Files::new(), replay);
    let system = m[0].text_joined();
    assert!(
        system.contains("pdf: 處理 PDF") && !system.contains("plan"),
        "{system}"
    );
    assert!(m[1].text_joined().contains("「plan」"));
}
