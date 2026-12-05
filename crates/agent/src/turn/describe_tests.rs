//! A model that cannot see asks one that can to describe the pictures (#586).

use anybot_provider::{ErrorKind, Part};
use anybot_store::Attachment;
use serde_json::{Value, json};

use super::describe::wanted;
use crate::SendMode;
use crate::prompt::shots::picture;
use crate::test_support::{Setup, Step, setup, wait_for};

const PNG: [u8; 12] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4];

async fn attach(s: &Setup, id: &str, data: &[u8]) -> Value {
    let a = Attachment {
        id: id.into(),
        name: "圖.png".into(),
        bytes: data.len() as u64,
        mime: "image/png".into(),
        image: true,
    };
    s.db.add_attachment(a.clone(), data.to_vec()).await.unwrap();
    json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": true, "mime": a.mime })
}

async fn send(s: &Setup, cid: &str, text: &str, files: Vec<Value>) {
    s.agent
        .send_with(s.thread, cid.into(), text.into(), SendMode::Queue, files)
        .await
        .unwrap();
}

async fn bodies(s: &Setup, kind: &str) -> Vec<Value> {
    let all = s.db.thread_history(s.thread).await.unwrap();
    all.into_iter()
        .filter(|e| e.data.kind == kind)
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

fn said_to(s: &Setup, provider: i64) -> Vec<String> {
    s.fake
        .calls()
        .into_iter()
        .filter(|(p, _)| *p == provider)
        .map(|(_, r)| {
            r.messages
                .iter()
                .flat_map(|m| m.content.iter())
                .filter_map(|p| match p {
                    Part::Text(t) => Some(t.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect()
}

fn blind_main(s: &Setup) {
    s.fake
        .script_with_image(1, vec![Step::Fail(ErrorKind::Unsupported)]);
}

fn describes(s: &Setup, provider: i64) {
    s.fake.script_with_image(
        provider,
        vec![Step::Text("一顆紅色按鈕"), Step::Usage(30, 5), Step::Done],
    );
}

// FR-prov-13
#[tokio::test]
async fn a_fallback_that_sees_describes_the_picture_for_the_main_model() {
    let s = setup("describe-basic", 2).await;
    blind_main(&s);
    describes(&s, 2);
    let f = attach(&s, "d001", &PNG).await;
    send(&s, "c1", "按鈕在哪", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    // the main model's second call has the words, not the picture
    let main = said_to(&s, 1);
    assert_eq!(main.len(), 2);
    assert!(main[1].contains("一顆紅色按鈕"), "{}", main[1]);
    // the describer was told the task
    let ask = said_to(&s, 2);
    assert_eq!(ask.len(), 1);
    assert!(ask[0].contains("按鈕在哪"), "{}", ask[0]);
    // it shows in the activity log and its usage counts
    let calls = bodies(&s, "model.call").await;
    let d: Vec<&Value> = calls
        .iter()
        .filter(|c| c["purpose"] == "describe_image")
        .collect();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0]["model"], "m1");
    assert_eq!(d[0]["input"], 30);
    let ended = bodies(&s, "turn.ended").await.pop().unwrap();
    assert!(ended["usage"]["input"].as_u64().unwrap() >= 30, "{ended}");
    // no "cannot see" note when the picture was told
    assert!(bodies(&s, "turn.note").await.is_empty());
}

// FR-prov-13
#[tokio::test]
async fn fallbacks_known_to_be_blind_are_skipped() {
    let s = setup("describe-skip", 3).await;
    blind_main(&s);
    s.db.mark_no_vision(2, "m1").await.unwrap();
    describes(&s, 3);
    let f = attach(&s, "d002", &PNG).await;
    send(&s, "c1", "看", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    assert!(said_to(&s, 2).is_empty());
    assert_eq!(said_to(&s, 3).len(), 1);
}

// FR-prov-13
#[tokio::test]
async fn a_fallback_that_refuses_pictures_is_marked_and_the_next_is_asked() {
    let s = setup("describe-refuse", 3).await;
    blind_main(&s);
    s.fake
        .script_with_image(2, vec![Step::Fail(ErrorKind::Unsupported)]);
    describes(&s, 3);
    let f = attach(&s, "d003", &PNG).await;
    send(&s, "c1", "看", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    assert!(s.db.is_no_vision(2, "m1").await.unwrap());
    assert!(said_to(&s, 1)[1].contains("一顆紅色按鈕"));
}

// FR-prov-13
#[tokio::test]
async fn the_same_picture_is_described_once_per_conversation() {
    let s = setup("describe-cache", 2).await;
    blind_main(&s);
    describes(&s, 2);
    let f = attach(&s, "d004", &PNG).await;
    send(&s, "c1", "看", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    send(&s, "c2", "再說一次", vec![]).await;
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    assert_eq!(said_to(&s, 2).len(), 1);
    let last = said_to(&s, 1).pop().unwrap();
    assert!(
        last.contains("一顆紅色按鈕") && last.contains("再說一次"),
        "{last}"
    );
}

// FR-prov-13
#[tokio::test]
async fn no_fallback_that_sees_is_the_old_way_with_a_hint() {
    let s = setup("describe-none", 1).await;
    blind_main(&s);
    let f = attach(&s, "d005", &PNG).await;
    send(&s, "c1", "看", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    assert!(said_to(&s, 1)[1].contains("這個模型看不到圖"));
    let notes = bodies(&s, "turn.note").await;
    assert!(
        notes
            .iter()
            .any(|n| n["text"].to_string().contains("note_no_vision_add")),
        "{notes:?}"
    );
}

// FR-prov-13
#[tokio::test]
async fn a_describer_that_fails_leaves_the_old_way_and_the_turn_goes_on() {
    let s = setup("describe-fail", 2).await;
    blind_main(&s);
    s.fake
        .script_with_image(2, vec![Step::Fail(ErrorKind::Temporary)]);
    let f = attach(&s, "d006", &PNG).await;
    send(&s, "c1", "看", vec![f]).await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let ended = bodies(&s, "turn.ended").await.pop().unwrap();
    assert_eq!(ended["reason"], "done", "{ended}");
    assert!(said_to(&s, 1)[1].contains("這個模型看不到圖"));
    // a busy service is not blind
    assert!(!s.db.is_no_vision(2, "m1").await.unwrap());
    let calls = bodies(&s, "model.call").await;
    assert!(
        calls
            .iter()
            .any(|c| c["purpose"] == "describe_image" && c["error_kind"] == "temporary"),
        "{calls:?}"
    );
}

#[test]
fn the_persons_pictures_and_unreadable_screens_are_described_good_screens_are_not() {
    let person = Part::Image {
        name: "a.png".into(),
        mime: "image/png".into(),
        data: vec![1],
    };
    assert!(wanted(&person));
    assert!(wanted(&picture("x", "image/png", vec![1], true)));
    assert!(!wanted(&picture("x", "image/png", vec![1], false)));
    assert!(!wanted(&Part::Text("t".into())));
}
