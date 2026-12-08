//! Unit tests for `chats`.
use super::*;
use crate::state::Bot;

fn m(role: &str, text: &str, at: i64) -> Message {
    Message {
        role: role.into(),
        text: text.into(),
        at,
        ..Message::default()
    }
}

// FR-mig-10: messages keep their ms time; one without a time takes the one before
#[test]
fn convert_keeps_words_and_replies_and_times() {
    let mut reply = m("Assistant", "", 0);
    reply.tool_calls = vec![crate::state::ToolCall {
        name: "shell".into(),
        args: r#"{"command":"ls -la"}"#.into(),
    }];
    let mut note = m("Assistant", "note", 9);
    note.note = true;
    let out = convert(&[
        m("User", "hi", 100),
        reply,
        m("Tool", "result", 200),
        note,
        m("Assistant", "  ", 300),
    ]);
    assert_eq!(out.len(), 2);
    assert_eq!((out[0].role, out[0].at_ms), (Role::User, 100));
    assert_eq!(
        (out[1].at_ms, out[1].tools[0].as_str()),
        (100, "shell: ls -la")
    );
}

#[test]
fn tool_lines_are_short() {
    assert_eq!(
        tool_line("browser", r#"{"action":"open","url":"https://a.b"}"#),
        "browser: open https://a.b"
    );
    assert_eq!(tool_line("now", "{}"), "now");
    assert!(
        tool_line("x", &format!(r#"{{"q":"{}"}}"#, "a".repeat(200)))
            .chars()
            .count()
            <= TOOL_LINE
    );
}

#[test]
fn chats_inside_state_come_before_the_files() {
    let dir = anybot_store::scratch::dir("legacy-chats", "inline");
    std::fs::create_dir_all(dir.join("chats")).unwrap();
    std::fs::write(
        dir.join("chats/bot-1.json"),
        r#"{"messages":[{"role":"User","text":"file","at":1}]}"#,
    )
    .unwrap();
    let bot = Bot {
        id: 1,
        messages: vec![m("User", "inline", 2)],
        ..Bot::default()
    };
    let t = threads_of(&dir, &bot);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].messages[0].text, "inline");
}

#[test]
fn the_archive_comes_first_and_threads_are_not_doubled() {
    let dir = anybot_store::scratch::dir("legacy-chats", "arch");
    crate::test_support::write_old_folder(&dir, &crate::test_support::Shape::default());
    std::fs::write(
        dir.join("chats/bot-2.json"),
        r#"{"messages":[{"role":"User","text":"and now?","at":5}],"archived":2,
            "threads":[["Trip plan",[{"role":"User","text":"plan a trip","at":1762299901000},{"role":"Assistant","text":"sure","at":0}]]]}"#,
    )
    .unwrap();
    let t = threads_of(
        &dir,
        &Bot {
            id: 2,
            ..Bot::default()
        },
    );
    assert_eq!(t.len(), 2);
    assert_eq!(
        t[0].messages
            .iter()
            .map(|m| m.text.as_str())
            .collect::<Vec<_>>(),
        ["first", "hello", "and now?"]
    );
    assert_eq!(t[1].title, "Trip plan");
    assert_ne!(t[0].key, t[1].key);
}
