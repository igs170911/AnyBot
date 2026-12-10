//! Property tests for the fixed thread-list bugs (#689).

use crate::test_support::temp_dir;
use crate::{Db, NewBot, NewEvent};
use proptest::prelude::*;

fn line() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        Just("  ".to_owned()),
        Just("\t".to_owned()),
        "[a-z]{1,5}",
        "[ a-z]{1,8}",
    ]
}

// bug: 2106c3b9
#[test]
fn the_preview_line_is_the_first_line_with_words_whatever_blank_lines_come_first() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let db = Db::open(&temp_dir("tlist-preview-prop")).unwrap();
    let bot = rt
        .block_on(db.create_bot(NewBot {
            name: "甲".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("甲"),
            pinned: true,
            sort: None,
            group_id: None,
        }))
        .unwrap()
        .id;
    let thread = rt.block_on(db.thread_for_bot(bot)).unwrap().unwrap().id;
    proptest!(ProptestConfig::with_cases(64), |(
        lines in proptest::collection::vec(line(), 0..6),
        crlf in any::<bool>(),
    )| {
        let text = lines.join(if crlf { "\r\n" } else { "\n" });
        let want = text
            .split('\n')
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or_default()
            .to_owned();
        let got = rt.block_on(async {
            let mut e = NewEvent::new("text.done", "bot", serde_json::json!({ "text": text }).to_string());
            e.thread_id = Some(thread);
            db.append(e).await.unwrap();
            db.bot_activity().await.unwrap()
        });
        let mine = got.iter().find(|a| a.bot_id == bot);
        prop_assert_eq!(mine.map(|a| a.line.as_str()), Some(want.as_str()));
    });
}

// bug: a7c283f9
#[test]
fn the_tool_a_bot_used_last_is_read_from_the_newest_call_of_the_conversation_whatever_else_happened()
 {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let n = std::cell::Cell::new(0u32);
    proptest!(ProptestConfig::with_cases(24), |(
        calls in proptest::collection::vec((1i64..3, prop_oneof![Just("browser"), Just("computer"), Just("shell")], "[a-z]{0,4}"), 0..12),
    )| {
        n.set(n.get() + 1);
        let db = Db::open(&temp_dir(&format!("last-calls-prop{}", n.get()))).unwrap();
        let got = rt.block_on(async {
            let mut seqs = Vec::new();
            for (thread, name, arg) in &calls {
                let body = serde_json::json!({ "id": "c", "name": name, "args": { "action": arg } }).to_string();
                let mut e = NewEvent::new("tool.call", "bot", body);
                e.thread_id = Some(*thread);
                seqs.push(db.append(e).await.unwrap());
            }
            let mut out = Vec::new();
            for thread in 1..3 {
                out.push(db.last_calls(thread, &["browser", "computer"]).await.unwrap());
            }
            (out, seqs)
        });
        let (out, seqs) = got;
        for (i, thread) in (1i64..3).enumerate() {
            for name in ["browser", "computer"] {
                let want = calls.iter().enumerate().rev().find(|(_, c)| c.0 == thread && c.1 == name).map(|(k, _)| seqs[k]);
                let found = out[i].iter().find(|c| c.name == name).map(|c| c.seq);
                prop_assert_eq!(found, want, "thread {} tool {}", thread, name);
            }
            prop_assert!(out[i].iter().all(|c| c.name != "shell"));
        }
    });
}
