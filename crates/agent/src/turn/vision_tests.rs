//! Tests of files in a message: what the model gets, and models that cannot see pictures.

use anybot_provider::{ErrorKind, Part, Request};
use anybot_store::Attachment;
use serde_json::{Value, json};

use crate::SendMode;
use crate::test_support::{Setup, Step, setup, wait_for};

const PNG: [u8; 12] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4];

async fn store(s: &Setup, id: &str, name: &str, data: &[u8]) -> Value {
    let image = anybot_store::image_mime(data);
    let a = Attachment {
        id: id.into(),
        name: name.into(),
        bytes: data.len() as u64,
        mime: image.unwrap_or("application/octet-stream").into(),
        image: image.is_some(),
    };
    s.db.add_attachment(a.clone(), data.to_vec()).await.unwrap();
    json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": a.image, "mime": a.mime })
}

async fn send(s: &Setup, cid: &str, text: &str, files: Vec<Value>) {
    s.agent
        .send_with(s.thread, cid.into(), text.into(), SendMode::Queue, files)
        .await
        .unwrap();
}

fn user_parts(req: &Request) -> Vec<Part> {
    req.messages
        .iter()
        .rfind(|m| m.role == anybot_provider::Role::User)
        .map(|m| m.content.clone())
        .unwrap_or_default()
}

fn texts(parts: &[Part]) -> Vec<String> {
    parts
        .iter()
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.clone()),
            _ => None,
        })
        // the date line that goes with the first message
        .filter(|t| !t.starts_with("【環境】"))
        .collect()
}

// FR-chat-8
#[tokio::test]
async fn text_file_clipped_at_20000() {
    let s = setup("attach-clip", 1).await;
    let long = "字".repeat(20_005);
    let f = store(&s, "aa01", "長.txt", long.as_bytes()).await;
    let short = store(&s, "aa02", "短.txt", "你好".as_bytes()).await;
    send(&s, "c1", "看檔案", vec![f, short]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let parts = texts(&user_parts(&s.fake.calls()[0].1));
    assert_eq!(parts[0], "看檔案");
    assert!(parts[1].starts_with("[附件「長.txt」"));
    assert!(parts[1].contains("…（後面省略 5 個字）"));
    let kept = parts[1].split("\n…").next().unwrap_or_default();
    assert_eq!(kept.matches('字').count(), 20_000);
    assert!(parts[2].contains("```\n你好\n```"));
}

// FR-chat-8
#[tokio::test]
async fn unreadable_file_note() {
    let s = setup("attach-unreadable", 1).await;
    let f = store(&s, "bb01", "資料.bin", &[0, 1, 2, 3]).await;
    send(&s, "c1", "", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let parts = texts(&user_parts(&s.fake.calls()[0].1));
    assert_eq!(parts.len(), 1);
    assert!(parts[0].contains("這裡讀不出內容，有這個檔案，可以用工具處理"));
}

// FR-chat-8
#[tokio::test]
async fn image_goes_as_part() {
    let s = setup("attach-image", 1).await;
    let f = store(&s, "cc01", "圖.png", &PNG).await;
    send(&s, "c1", "看圖", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let parts = user_parts(&s.fake.calls()[0].1);
    assert!(parts.iter().any(|p| matches!(p,
        Part::Image { mime, data, .. } if mime == "image/png" && data == &PNG)));
}

// FR-prov-13
#[tokio::test]
async fn retry_without_image_and_remember() {
    let s = setup("attach-vision", 1).await;
    s.fake
        .script_with_image(1, vec![Step::Fail(ErrorKind::Unsupported)]);
    let f = store(&s, "dd01", "圖.png", &PNG).await;
    send(&s, "c1", "看圖", vec![f.clone()]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let calls = s.fake.calls();
    assert_eq!(calls.len(), 2);
    assert!(
        calls[0]
            .1
            .messages
            .iter()
            .any(anybot_provider::Message::has_image)
    );
    assert!(
        !calls[1]
            .1
            .messages
            .iter()
            .any(anybot_provider::Message::has_image)
    );
    let line = texts(&user_parts(&calls[1].1)).join("\n");
    assert!(line.contains("這個模型看不到圖"));
    assert!(s.db.is_no_vision(1, "m0").await.unwrap());
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    let crate::projection::Item::Bot { text, notes, .. } = &page.items[1] else {
        unreachable!("bot item");
    };
    assert_eq!(text, "好");
    assert!(notes.iter().any(|n| n.contains("note_no_vision")));
}

// FR-prov-13
#[tokio::test]
async fn remembered_model_gets_no_image() {
    let s = setup("attach-vision-known", 1).await;
    s.db.mark_no_vision(1, "m0").await.unwrap();
    let f = store(&s, "ee01", "圖.png", &PNG).await;
    send(&s, "c1", "看圖", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let calls = s.fake.calls();
    assert_eq!(calls.len(), 1);
    assert!(
        !calls[0]
            .1
            .messages
            .iter()
            .any(anybot_provider::Message::has_image)
    );
}

#[tokio::test]
async fn queued_message_keeps_its_files() {
    let s = setup("attach-queue", 1).await;
    let gate = std::sync::Arc::new(tokio::sync::Notify::new());
    s.fake.script(
        1,
        vec![Step::Text("一"), Step::Gate(gate.clone()), Step::Done],
    );
    send(&s, "c1", "第一句", vec![]).await;
    crate::test_support::wait_delta(&s).await;
    let f = store(&s, "ff01", "附.txt", "內容".as_bytes()).await;
    send(&s, "c2", "排隊", vec![f]).await;
    s.fake.script(1, vec![Step::Text("二"), Step::Done]);
    gate.notify_one();
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let calls = s.fake.calls();
    assert_eq!(calls.len(), 2);
    let joined = texts(&user_parts(&calls[1].1)).join("\n");
    assert!(joined.contains("排隊"));
    assert!(joined.contains("```\n內容\n```"));
}
