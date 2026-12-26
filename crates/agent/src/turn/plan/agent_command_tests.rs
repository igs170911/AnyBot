//! What is handed to an external agent as its own command (INV-acp-3): the bare words of the person, once.

use std::sync::Arc;

use anybot_provider::Part;
use anybot_store::Attachment;
use serde_json::{Value, json};

use crate::SendMode;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, results_in};

const PNG: [u8; 12] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4];

async fn talk(name: &str) -> L {
    lp(name, vec![], None, |_| Reply::text("好")).await
}

async fn store(l: &L, id: &str, name: &str, data: &[u8]) -> Value {
    let image = anybot_store::image_mime(data);
    let a = Attachment {
        id: id.into(),
        name: name.into(),
        bytes: data.len() as u64,
        mime: image.unwrap_or("application/octet-stream").into(),
        image: image.is_some(),
    };
    l.db.add_attachment(a.clone(), data.to_vec()).await.unwrap();
    json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": a.image, "mime": a.mime })
}

/// Every command the model was handed so far (a title is asked for in between).
fn commands(l: &L) -> Vec<String> {
    let all = l.gw.requests().into_iter();
    all.filter_map(|r| r.command).collect()
}

// INV-acp-3
#[tokio::test]
async fn a_message_that_starts_with_a_slash_is_offered_as_a_command_and_others_are_not() {
    let l = talk("agent-command").await;
    for (i, text) in ["/init", "你好", "請用 /init", "/etc/hosts 是什麼"]
        .iter()
        .enumerate()
    {
        l.say(&format!("c{i}"), text).await;
        l.wait("turn.ended", i + 1).await;
        l.idle().await;
    }
    // the last one is no command either: the provider knows, it has the agent's own list
    assert_eq!(commands(&l), ["/init", "/etc/hosts 是什麼"]);
}

#[tokio::test]
async fn the_picture_and_the_text_file_sent_with_a_command_come_along() {
    let l = talk("agent-command-files").await;
    let files = vec![
        store(&l, "a1", "shot.png", &PNG).await,
        store(&l, "b2", "log.txt", "第 3 行壞了".as_bytes()).await,
    ];
    l.agent
        .send_with(
            l.thread,
            "c1".into(),
            "/review 首頁".into(),
            SendMode::Queue,
            files,
        )
        .await
        .unwrap();
    l.wait("turn.ended", 1).await;
    let req = l.gw.requests().remove(0);
    let command = req.command.unwrap();
    assert!(command.starts_with("/review 首頁\n\n"), "{command}");
    assert!(command.contains("第 3 行壞了"), "{command}");
    let parts = &req.messages.last().unwrap().content;
    assert!(parts.iter().any(|p| matches!(p, Part::Image { .. })));
}

#[tokio::test]
async fn a_command_is_sent_once_and_commands_of_anybot_stay_here() {
    let l = lp(
        "agent-command-once",
        vec![Probe::ok("look") as Arc<_>],
        None,
        |r| match results_in(r) {
            0 => Reply::calls(&[("c1", "look", json!({}))]),
            _ => Reply::text("好"),
        },
    )
    .await;
    l.say("c1", "/init").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    assert_eq!(commands(&l), ["/init"], "not again with the tool's result");
    let before = l.gw.requests().len();
    l.say("c2", "/plan 改首頁").await;
    l.wait("turn.ended", 2).await;
    assert!(l.gw.requests().len() > before);
    assert_eq!(commands(&l), ["/init"], "/plan is AnyBot's own");
}
