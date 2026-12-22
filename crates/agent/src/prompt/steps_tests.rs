//! Tests of how tool steps, summaries and collapsed results are replayed.

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::json;

use super::steps::{Replay, turn_notes};
use super::{Files, build_messages_with};
use crate::test_support::ev;

fn stored(seq: u64, kind: &str, body: &serde_json::Value) -> Event {
    Event {
        seq,
        at_ms: 0,
        data: ev(1, Some(1), kind, body),
    }
}

fn history() -> Vec<Event> {
    let long = "長".repeat(300);
    vec![
        stored(1, "chat.user", &json!({ "text": "看檔案" })),
        stored(
            2,
            "step.model",
            &json!({ "text": "我來看", "calls": [{ "id": "t1", "name": "read", "args": { "p": 1 } }],
                "thinking": { "text": "想想", "signature": "sig", "model": "claude-a" } }),
        ),
        stored(3, "tool.started", &json!({ "id": "t1" })),
        stored(
            4,
            "tool.finished",
            &json!({ "id": "t1", "outcome": "done", "text": long }),
        ),
        stored(
            5,
            "text.done",
            &json!({ "text": "我來看\n\n看完了", "final": "看完了" }),
        ),
        stored(6, "chat.user", &json!({ "text": "謝謝" })),
    ]
}

fn build(events: &[Event], model: Option<&str>) -> Vec<Message> {
    let replay = Replay {
        model,
        ..Replay::default()
    };
    build_messages_with("", events, &Files::new(), replay)
}

fn parts(m: &Message) -> &[Part] {
    &m.content
}

#[test]
fn a_tool_step_comes_back_as_call_and_result_with_the_final_words_once() {
    let m = build(&history(), None);
    let roles: Vec<Role> = m.iter().map(|x| x.role).collect();
    assert_eq!(
        roles,
        [
            Role::System,
            Role::User,
            Role::Assistant,
            Role::User,
            Role::Assistant,
            Role::User
        ]
    );
    assert!(
        matches!(&parts(&m[2])[1], Part::ToolUse { id, name, .. } if id == "t1" && name == "read")
    );
    assert!(matches!(&parts(&m[3])[0], Part::ToolResult { id, is_error: false, .. } if id == "t1"));
    assert_eq!(m[4].text_joined(), "看完了");
}

#[test]
fn claude_thinking_goes_back_only_to_the_model_that_wrote_it() {
    let has_thinking = |model: Option<&str>| {
        let m = build(&history(), model);
        parts(&m[2])
            .iter()
            .any(|p| matches!(p, Part::Thinking { signature, .. } if signature == "sig"))
    };
    assert!(has_thinking(Some("claude-a")));
    assert!(!has_thinking(Some("claude-b")));
    assert!(!has_thinking(None));
}

#[test]
fn collapsed_results_become_a_note_with_their_number() {
    let mut e = history();
    e.insert(
        5,
        stored(5, "context.collapsed", &json!({ "before_seq": 6 })),
    );
    let m = build(&e, None);
    let Part::ToolResult { content, .. } = &parts(&m[3])[0] else {
        panic!("no result");
    };
    assert!(content.contains("結果已收起，編號 #4"), "{content}");
    // results at or after the line are whole
    e[3] = stored(
        4,
        "tool.finished",
        &json!({ "id": "t1", "outcome": "done", "text": "短" }),
    );
    let m = build(&e, None);
    assert!(matches!(&parts(&m[3])[0], Part::ToolResult { content, .. } if content == "短"));
}

// FR-loop-12
#[test]
fn a_summary_replaces_what_it_covers_and_keeps_the_users_words() {
    let mut e = history();
    e.push(stored(
        7,
        "context.summary",
        &json!({ "text": "目標：看檔", "keep_from_seq": 5, "recent_user": ["看檔案", "謝謝"] }),
    ));
    let m = build(&e, None);
    assert_eq!(
        m.len(),
        4,
        "system, summary, the kept answer, the last words: {m:?}"
    );
    let first = m[1].text_joined();
    assert!(first.contains("較早的對話已整理成摘要") && first.contains("目標：看檔"));
    assert!(
        first.contains("看檔案"),
        "the user's own words are kept as written"
    );
    assert_eq!(m[2].text_joined(), "看完了");
}

// FR-loop-18
#[test]
fn calls_without_results_are_told_whether_they_may_have_run() {
    let e = vec![
        stored(1, "chat.user", &json!({ "text": "做" })),
        stored(
            2,
            "step.model",
            &json!({ "text": "", "calls": [
                { "id": "a", "name": "x", "args": {} }, { "id": "b", "name": "y", "args": {} }] }),
        ),
        stored(3, "tool.started", &json!({ "id": "a" })),
    ];
    let m = build(&e, None);
    let results: Vec<(&str, &str)> = parts(&m[3])
        .iter()
        .filter_map(|p| match p {
            Part::ToolResult { id, content, .. } => Some((id.as_str(), content.as_str())),
            _ => None,
        })
        .collect();
    assert!(results[0].1.contains("可能已經執行過"));
    assert!(results[1].1.contains("沒有執行"));
}

#[test]
fn a_hint_or_an_interjection_joins_the_results_message() {
    let mut e = history();
    e.truncate(4);
    e.push(stored(
        5,
        "loop.hint",
        &json!({ "text": "用方法 A：換路徑" }),
    ));
    let m = build(&e, None);
    assert_eq!(m.len(), 4);
    assert!(matches!(parts(&m[3]).last(), Some(Part::Text(t)) if t.contains("用方法 A")));
}

// #496: an old ask_bot is told apart from this turn's
#[test]
fn after_a_summary_the_turn_says_what_it_called_and_old_words_are_dated() {
    let mut e = vec![
        stored(1, "chat.user", &json!({ "text": "@研究助理 幫我查" })),
        stored(
            2,
            "step.model",
            &json!({ "text": "", "calls": [{ "id": "a", "name": "ask_bot", "args": {} }] }),
        ),
        stored(3, "text.done", &json!({ "text": "問了", "final": "問了" })),
        stored(4, "chat.user", &json!({ "text": "汽座研究" })),
        stored(
            5,
            "step.model",
            &json!({ "text": "", "calls": [{ "id": "b", "name": "web_fetch", "args": {} }] }),
        ),
    ];
    e.push(stored(
        6,
        "context.summary",
        &json!({ "text": "目標：研究", "keep_from_seq": 4,
            "recent_user": ["[2026-12-04 10:17 UTC] @研究助理 幫我查"] }),
    ));
    let m = build(&e, None);
    let all: String = m
        .iter()
        .map(Message::text_joined)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("[2026-12-04 10:17 UTC] @研究助理"), "{all}");
    assert!(all.contains("不是這一輪的要求"), "{all}");
    assert!(
        all.contains("呼叫過的工具：web_fetch。") && !all.contains("呼叫過的工具：ask_bot"),
        "{all}"
    );
    // with no summary nothing is added
    let none = build(&e[..5], None);
    assert!(!none.iter().any(|m| m.text_joined().contains("【事實")));
}

fn partial_call() -> Vec<Event> {
    vec![
        stored(1, "chat.user", &json!({ "text": "做" })),
        stored(
            2,
            "tool.call",
            &json!({ "id": "a", "name": "x", "partial": true,
                "args": { "action": "batch", "steps": [{ "n": 1 }] } }),
        ),
        stored(3, "tool.started", &json!({ "id": "a" })),
    ]
}

// INV-early-4
#[test]
fn a_call_started_while_written_that_never_got_its_step_is_told_as_one_that_may_have_run() {
    let m = build(&partial_call(), None);
    let uses: Vec<&Part> = parts(&m[2])
        .iter()
        .filter(|p| matches!(p, Part::ToolUse { .. }))
        .collect();
    assert!(
        matches!(uses[..], [Part::ToolUse { args_json, .. }] if args_json.contains(r#""n":1"#)),
        "{m:?}"
    );
    assert!(
        matches!(&parts(&m[3])[0], Part::ToolResult { content, is_error: true, .. } if content.contains("可能已經執行過")),
        "{m:?}"
    );
}

// INV-early-3
#[test]
fn a_call_started_while_written_reads_the_same_as_one_that_was_not_once_its_step_is_written() {
    let whole = json!({ "action": "batch", "steps": [{ "n": 1 }, { "n": 2 }] });
    let step = stored(
        4,
        "step.model",
        &json!({ "text": "", "calls": [{ "id": "a", "name": "x", "args": whole }] }),
    );
    let done = stored(
        5,
        "tool.finished",
        &json!({ "id": "a", "outcome": "done", "text": "did 1,2" }),
    );
    let mut early = partial_call();
    early.extend([step.clone(), done.clone()]);
    let plain = vec![
        stored(1, "chat.user", &json!({ "text": "做" })),
        step,
        stored(3, "tool.started", &json!({ "id": "a" })),
        done,
    ];
    assert_eq!(
        format!("{:?}", build(&early, None)),
        format!("{:?}", build(&plain, None))
    );
}

#[test]
fn the_tools_of_an_answer_written_again_are_not_this_turns() {
    let mut events = history();
    events.truncate(5);
    events.push(stored(6, "context.summary", &json!({})));
    assert_eq!(turn_notes(&events, &[])[&1], ["read"]);
    assert!(turn_notes(&events, &[(Some(1), 1)])[&1].is_empty());
}
