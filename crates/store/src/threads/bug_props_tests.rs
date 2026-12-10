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
