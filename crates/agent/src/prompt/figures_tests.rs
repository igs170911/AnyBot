//! Tests of figure blocks of old answers shrunk to one line for the model.

use anybot_provider::{Part, Role};
use anybot_store::Event;
use proptest::prelude::*;
use serde_json::json;

use super::build_messages;
use super::figures::shrink;
use crate::test_support::ev;

fn widget(n: usize) -> String {
    let rows = "<ab-stat label=\"項目\" value=\"7\"/>".repeat(n);
    format!("```widget\n<ab-card title=\"季報\">{rows}</ab-card>\n```")
}

#[test]
fn a_long_figure_becomes_one_line_with_its_kind_title_size_and_id() {
    let fig = widget(20);
    let out = shrink(&format!("先看圖：\n\n{fig}\n\n以上。"), 42);
    let chars = fig.chars().count();
    assert_eq!(
        out,
        format!(
            "先看圖：\n\n[圖：widget「季報」，原文 {chars} 字，要看用 read_result，id=42]\n\n以上。"
        )
    );
}

#[test]
fn titles_come_from_each_kind_and_are_left_out_when_there_is_none() {
    let pad = "x".repeat(400);
    let chart = format!("```chart\n{{\"type\":\"bar\",\"title\":\"銷售\",\"pad\":\"{pad}\"}}\n```");
    assert!(shrink(&chart, 1).contains("chart「銷售」"));
    let mer = format!("```mermaid\ngraph TD\ntitle 流程\nA-->B\n%% {pad}\n```");
    assert!(shrink(&mer, 1).contains("mermaid「流程」"));
    let mark = format!("```markmap\n# 想法\n- {pad}\n```");
    assert!(shrink(&mark, 1).contains("markmap「想法」"));
    let none = format!("```mermaid\ngraph TD\nA-->B\n%% {pad}\n```");
    assert!(shrink(&none, 1).starts_with("[圖：mermaid，原文"));
}

#[test]
fn code_blocks_tables_short_figures_and_unclosed_fences_stay() {
    let table = "| a | b |\n|---|---|\n| 1 | 2 |\n";
    let code = format!("```python\n# {}\n```\n", "x".repeat(400));
    let inside = format!("````md\n{}\n````\n", widget(20));
    let short = "```widget\n<ab-card title=\"小\"/>\n```\n";
    let open = format!("{}\n以後的字", widget(20).trim_end_matches("\n```"));
    for t in [table.to_owned(), code, inside, short.to_owned(), open] {
        assert_eq!(shrink(&t, 1), t);
    }
}

// INV-ctx-3
#[test]
fn the_stored_answer_is_not_changed_and_the_model_reads_one_line() {
    let fig = widget(20);
    let events: Vec<Event> = vec![
        stored(1, "chat.user", &json!({ "text": "畫" })),
        stored(
            2,
            "text.done",
            &json!({ "text": format!("好\n{fig}"), "final": format!("好\n{fig}") }),
        ),
        stored(3, "chat.user", &json!({ "text": "再來" })),
    ];
    let before = events.clone();
    let msgs = build_messages("x", &events);
    let said: String = msgs
        .iter()
        .filter(|m| m.role == Role::Assistant)
        .flat_map(|m| &m.content)
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        said.contains("[圖：widget「季報」") && said.contains("id=2"),
        "{said}"
    );
    assert!(!said.contains("<ab-stat"));
    assert_eq!(events, before);
}

fn stored(seq: u64, kind: &str, body: &serde_json::Value) -> Event {
    Event {
        seq,
        at_ms: 0,
        data: ev(1, Some(1), kind, body),
    }
}

#[derive(Debug, Clone)]
enum Piece {
    Prose(String),
    Table,
    Code(String),
    Fig(&'static str, String),
}

impl Piece {
    fn text(&self) -> String {
        match self {
            Self::Prose(s) => s.clone(),
            Self::Table => "| 月 | 數 |\n|---|---|\n| 一 | 1 |".into(),
            Self::Code(b) => format!("```python\n{b}\n```"),
            Self::Fig(k, b) => format!("```{k}\n{b}\n```"),
        }
    }

    /// What the model should read: a marker where a long figure was.
    fn expected(&self) -> String {
        match self {
            Self::Fig(..) if self.text().chars().count() >= 300 => "<GONE>".into(),
            _ => self.text(),
        }
    }
}

fn pieces() -> impl Strategy<Value = Vec<Piece>> {
    let body = "[a-z \"=<>{}:,中文\n]{0,700}";
    let piece = prop_oneof![
        "[a-z中文，。 ]{0,60}".prop_map(Piece::Prose),
        Just(Piece::Table),
        body.prop_map(Piece::Code),
        (
            prop::sample::select(vec!["widget", "chart", "mermaid", "markmap"]),
            body
        )
            .prop_map(|(k, b)| Piece::Fig(k, b)),
    ];
    prop::collection::vec(piece, 0..8)
}

/// Lines that are a figure stand-in become the marker again.
fn marked(out: &str) -> String {
    out.split('\n')
        .map(|l| {
            if l.starts_with("[圖：") {
                "<GONE>"
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

proptest! {
    // INV-ctx-3
    #[test]
    fn only_long_figures_change_and_never_grow(ps in pieces(), seq in 1u64..1000) {
        let text = ps.iter().map(Piece::text).collect::<Vec<_>>().join("\n");
        let want = ps.iter().map(Piece::expected).collect::<Vec<_>>().join("\n");
        let out = shrink(&text, seq);
        prop_assert_eq!(marked(&out), want);
        prop_assert!(out.chars().count() <= text.chars().count());
        // asking again of the same event gives the same words
        prop_assert_eq!(&shrink(&text, seq), &out);
    }

    // INV-ctx-3
    #[test]
    fn a_figure_that_is_not_closed_is_left_with_everything_after_it(
        ps in pieces(), tail in "[a-z中文\n ]{0,200}", kind in prop::sample::select(vec!["widget", "chart", "mermaid", "markmap"])
    ) {
        let head = ps.iter().map(Piece::text).collect::<Vec<_>>().join("\n");
        let open = format!("\n```{kind}\n{}{tail}", "字".repeat(400));
        let out = shrink(&format!("{head}{open}"), 7);
        prop_assert!(out.ends_with(&open), "{out}");
    }

    // INV-ctx-3
    // INV-ctx-2
    #[test]
    fn an_answer_reads_the_same_however_many_events_follow(
        ps in pieces(),
        more in prop::collection::vec((0usize..4, 0u64..60), 0..12),
    ) {
        let text = ps.iter().map(Piece::text).collect::<Vec<_>>().join("\n");
        let mut events = vec![
            stored(1, "chat.user", &json!({ "text": "畫" })),
            stored(2, "text.done", &json!({ "text": text, "final": text })),
        ];
        let said = |events: &[Event]| -> Vec<String> {
            build_messages("x", events)
                .iter()
                .filter(|m| m.role == Role::Assistant)
                .flat_map(|m| &m.content)
                .filter_map(|p| match p {
                    Part::Text(t) => Some(t.clone()),
                    _ => None,
                })
                .collect()
        };
        let first = said(&events);
        for (i, (kind, n)) in more.into_iter().enumerate() {
            let seq = 3 + i as u64;
            events.push(match kind {
                0 => stored(seq, "chat.user", &json!({ "text": "再說" })),
                1 => stored(seq, "text.done", &json!({ "text": "好" })),
                2 => stored(seq, "context.collapsed", &json!({ "before_seq": n })),
                _ => stored(seq, "tool.finished", &json!({ "id": "t", "outcome": "done", "text": "r" })),
            });
        }
        let later = said(&events);
        prop_assert_eq!(&later[..first.len()], &first[..]);
    }
}
