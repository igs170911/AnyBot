//! Tests of what a model is told about the files that came with a message.

use anybot_provider::{ErrorKind, Message, Part, ProviderError, Role};
use anybot_store::Attachment;
use serde_json::{Value, json};

use super::{
    Files, MAX_TEXT_CHARS, clip, human, parts_for, read_text, rejects_images, without_images,
};
use crate::SendMode;
use crate::test_support::{Setup, setup, wait_for};

fn att(id: &str, name: &str, bytes: u64, image: bool) -> Value {
    json!({"id": id, "name": name, "bytes": bytes, "image": image, "mime": "image/jpeg"})
}

fn files(id: &str, data: &[u8]) -> Files {
    Files::from([(id.to_owned(), data.to_vec())])
}

fn only_text(parts: &[Part]) -> String {
    assert_eq!(parts.len(), 1, "{parts:?}");
    let Part::Text(t) = &parts[0] else {
        panic!("not text: {parts:?}");
    };
    t.clone()
}

#[test]
fn sizes_are_shown_in_bytes_kilobytes_or_megabytes() {
    assert_eq!(human(0), "0 B");
    assert_eq!(human(1023), "1023 B");
    assert_eq!(human(2048), "2.0 KB");
    assert_eq!(human(3 * 1_048_576), "3.0 MB");
}

#[test]
fn text_is_read_only_when_it_is_valid_utf8_without_a_zero_byte() {
    assert_eq!(read_text("héllo".as_bytes()), Some("héllo"));
    assert_eq!(read_text(b"ab\0cd"), None);
    assert_eq!(read_text(&[0xff, 0xfe, 0x41]), None);
    assert_eq!(read_text(b""), Some(""));
    let mut late_zero = vec![b'a'; 9000];
    late_zero.push(0);
    assert!(
        read_text(&late_zero).is_some(),
        "only the start is checked for zero bytes"
    );
}

#[test]
fn clip_keeps_short_text_and_says_how_much_of_long_text_was_left_out() {
    assert_eq!(clip("short"), "short");
    let exact = "a".repeat(MAX_TEXT_CHARS);
    assert_eq!(clip(&exact), exact);
    let long = "字".repeat(MAX_TEXT_CHARS + 7);
    let got = clip(&long);
    assert!(got.starts_with(&"字".repeat(MAX_TEXT_CHARS)));
    assert!(got.ends_with("…（後面省略 7 個字）"), "{got}");
}

#[test]
fn a_picture_goes_as_it_is_with_a_line_that_names_it() {
    let parts = parts_for(&att("p1", "貓.jpg", 4, true), &files("p1", &[1, 2, 3, 4]));
    assert_eq!(parts.len(), 2);
    assert_eq!(
        parts[0],
        Part::Text("[附件圖片「貓.jpg」，就是下面這張。]".into())
    );
    assert_eq!(
        parts[1],
        Part::Image {
            name: "貓.jpg".into(),
            mime: "image/jpeg".into(),
            data: vec![1, 2, 3, 4]
        }
    );
}

#[test]
fn a_picture_without_a_mime_is_taken_as_png() {
    let a = json!({"id": "p1", "name": "x", "bytes": 1, "image": true});
    let parts = parts_for(&a, &files("p1", &[1]));
    assert!(matches!(&parts[1], Part::Image { mime, .. } if mime == "image/png"));
}

#[test]
fn a_picture_whose_bytes_are_gone_is_said_to_be_unreadable() {
    let t = only_text(&parts_for(&att("gone", "a.png", 4, true), &Files::new()));
    assert_eq!(t, "[附件圖片「a.png」讀不出來。]");
}

#[test]
fn a_text_file_is_shown_in_a_code_block_with_its_size() {
    let t = only_text(&parts_for(
        &att("t1", "notes.txt", 11, false),
        &files("t1", b"hello\nworld"),
    ));
    assert_eq!(t, "[附件「notes.txt」（11 B）。]\n```\nhello\nworld\n```");
}

#[test]
fn a_long_text_file_is_clipped() {
    let big = "x".repeat(MAX_TEXT_CHARS + 50);
    let t = only_text(&parts_for(
        &att("t1", "big.txt", big.len() as u64, false),
        &files("t1", big.as_bytes()),
    ));
    assert!(t.contains("後面省略 50 個字"), "{}", &t[t.len() - 80..]);
}

#[test]
fn a_file_that_is_not_text_is_only_announced() {
    let t = only_text(&parts_for(
        &att("b1", "data.bin", 2048, false),
        &files("b1", &[0, 1, 2]),
    ));
    assert_eq!(
        t,
        "[附件「data.bin」（2.0 KB），這裡讀不出內容，有這個檔案，可以用工具處理。]"
    );
}

#[test]
fn a_file_with_no_bytes_or_no_name_still_gets_a_line() {
    let t = only_text(&parts_for(&json!({"id": "x"}), &Files::new()));
    assert!(t.contains("「檔案」") && t.contains("0 B"), "{t}");
}

fn mixed() -> Vec<Message> {
    vec![
        Message {
            role: Role::User,
            content: vec![
                Part::Text("看".into()),
                Part::Image {
                    name: "a.png".into(),
                    mime: "image/png".into(),
                    data: vec![1],
                },
            ],
        },
        Message::text(Role::Assistant, "好"),
    ]
}

#[test]
fn pictures_are_replaced_by_a_line_that_says_the_model_cannot_see_them() {
    let out = without_images(&mixed());
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].role, Role::User);
    assert_eq!(out[0].content[0], Part::Text("看".into()));
    assert_eq!(
        out[0].content[1],
        Part::Text("[附件圖片「a.png」，這個模型看不到圖]".into())
    );
    assert_eq!(out[1], mixed()[1]);
    assert!(!out.iter().any(Message::has_image));
}

#[test]
fn a_picture_a_tool_took_is_left_out_without_a_line() {
    let shot = Message {
        role: Role::User,
        content: vec![
            Part::ToolResult {
                id: "c".into(),
                content: "畫面".into(),
                is_error: false,
            },
            super::super::shots::picture("p1", "image/jpeg", vec![1], false),
        ],
    };
    let out = without_images(&[shot]);
    assert_eq!(out[0].content.len(), 1);
    assert!(matches!(out[0].content[0], Part::ToolResult { .. }));
}

#[test]
fn only_unsupported_or_a_plain_400_looks_like_a_refusal_of_pictures() {
    let coded = |status: &str| anybot_core::coded("http_status", &[("status", status)]);
    let e = |kind, message: String| ProviderError { kind, message };
    assert!(rejects_images(&ProviderError::new(ErrorKind::Unsupported)));
    // a bare 400 says nothing about pictures
    assert!(!rejects_images(&e(ErrorKind::Other, coded("400"))));
    let said = |what: &str| {
        let http = ProviderError::http(ErrorKind::Other, 400).message;
        anybot_core::coded("provider_said", &[("what", &http), ("said", what)])
    };
    // husky, malamute: the model takes no images
    assert!(rejects_images(&e(
        ErrorKind::Other,
        said("At most 0 image(s) may be provided in one prompt")
    )));
    assert!(rejects_images(&e(
        ErrorKind::Other,
        said("'malamute' is not a multimodal model")
    )));
    // xAI: a picture that is too small is a plain error, the model sees fine
    assert!(!rejects_images(&e(
        ErrorKind::Other,
        said("Image has 256 total pixels (16x16), which is below the minimum of 512 pixels.")
    )));
    assert!(!rejects_images(&e(ErrorKind::Other, coded("500"))));
    assert!(!rejects_images(&ProviderError::new(ErrorKind::Temporary)));
    assert!(!rejects_images(&ProviderError::new(ErrorKind::AuthInvalid)));
}

async fn store(s: &Setup, id: &str, data: &[u8]) -> Value {
    let a = Attachment {
        id: id.into(),
        name: format!("{id}.txt"),
        bytes: data.len() as u64,
        mime: "text/plain".into(),
        image: false,
    };
    s.db.add_attachment(a, data.to_vec()).await.unwrap();
    att(id, &format!("{id}.txt"), data.len() as u64, false)
}

#[tokio::test]
async fn load_files_reads_each_named_attachment_once_and_skips_missing_ones() {
    let s = setup("attach-load", 1).await;
    let one = store(&s, "f1", b"one").await;
    let two = store(&s, "f2", b"two").await;
    let ghost = att("never-stored", "x.txt", 1, false);
    s.agent
        .send_with(
            s.thread,
            "c1".into(),
            "看".into(),
            SendMode::Queue,
            vec![one.clone(), two, one, ghost],
        )
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let events = s.db.thread_history(s.thread).await.unwrap();
    let loaded = s.agent.load_files(&events).await.unwrap();
    let mut ids: Vec<&String> = loaded.keys().collect();
    ids.sort();
    assert_eq!(ids, ["f1", "f2"]);
    assert_eq!(loaded["f1"], b"one");
}

#[tokio::test]
async fn load_files_ignores_events_that_are_not_user_messages() {
    let s = setup("attach-none", 1).await;
    s.agent
        .send(s.thread, "c1".into(), "沒有附件".into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let events = s.db.thread_history(s.thread).await.unwrap();
    assert!(s.agent.load_files(&events).await.unwrap().is_empty());
    assert!(s.agent.load_files(&[]).await.unwrap().is_empty());
}
