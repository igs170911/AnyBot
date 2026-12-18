//! Whole turns through the real model husky (run by `make check-all`).

mod early_real_tests;
mod figure_real_tests;

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use anybot_provider::husky::{Husky, Xai};
use anybot_provider::{Backoff, Event, Message, OpenAi, ProviderError, Request, Timeouts};
use anybot_store::{Attachment, BotModel};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput, Toolbox};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::test_support::{build, wait_for};
use crate::{Agent, Gateway, SendMode};

/// A 1x1 PNG, a real picture.
/// A 64x64 solid red PNG (xAI refuses pictures under 512 pixels).
const RED: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0xd, 0xa, 0x1a, 0xa, 0, 0, 0, 0xd, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    0x40, 0, 0, 0, 0x40, 8, 2, 0, 0, 0, 0x25, 0xb, 0xe6, 0x89, 0, 0, 0, 0x4b, 0x49, 0x44, 0x41,
    0x54, 0x78, 0xda, 0xed, 0xcf, 0x41, 9, 0, 0, 8, 0, 0xb1, 0xeb, 0x5f, 0x5a, 0x23, 0xf8, 0x16, 6,
    0x2b, 0xb0, 0xa6, 0x5e, 0x4b, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40,
    0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40,
    0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40,
    0x40, 0x40, 0x40, 0xe0, 0xb2, 0xa9, 0xdc, 0xf0, 0xe2, 0x60, 0xe8, 0xb9, 0xf7, 0, 0, 0, 0, 0x49,
    0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// A 16x16 red PNG: below xAI's 512-pixel minimum.
const TINY: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0xd, 0xa, 0x1a, 0xa, 0, 0, 0, 0xd, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    0x10, 0, 0, 0, 0x10, 8, 2, 0, 0, 0, 0x90, 0x91, 0x68, 0x36, 0, 0, 0, 0x16, 0x49, 0x44, 0x41,
    0x54, 0x78, 0xda, 0x63, 0xf8, 0xcf, 0xc0, 0x40, 0x12, 0x62, 0x18, 0xd5, 0x30, 0xaa, 0x61, 0xf8,
    0x6a, 0, 0, 0x90, 0xf9, 0xff, 1, 0xf2, 0xee, 0xe8, 0x57, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44,
    0xae, 0x42, 0x60, 0x82,
];

const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54,
    0x78, 0x9c, 0x63, 0xf8, 0xff, 0xff, 0x3f, 0, 5, 0xfe, 2, 0xfe, 0xa7, 0x35, 0x81, 0x84, 0, 0, 0,
    0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Sends every call to husky and remembers whether it carried a picture.
struct Real {
    client: OpenAi,
    pictures: Mutex<Vec<bool>>,
}

impl Real {
    fn husky() -> Arc<Self> {
        match Husky::load() {
            Ok(h) => Self::to(&h.url, h.key),
            Err(e) => unreachable!("{e}"),
        }
    }

    fn grok() -> Arc<Self> {
        match Xai::load() {
            Ok(x) => Self::to(&x.url, x.key),
            Err(e) => unreachable!("{e}"),
        }
    }

    fn to(url: &str, key: String) -> Arc<Self> {
        let client = match OpenAi::new(url, Some(key), Timeouts::default(), Backoff::default()) {
            Ok(c) => c,
            Err(e) => unreachable!("{e:?}"),
        };
        Arc::new(Self {
            client,
            pictures: Mutex::default(),
        })
    }
}

impl Gateway for Real {
    fn chat(
        &self,
        _provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        if req.max_tokens.is_none() {
            let has = req.messages.iter().any(Message::has_image);
            self.pictures.lock().unwrap().push(has);
        }
        Box::pin(async move { Ok(self.client.chat(&req)) })
    }
}

/// A tool whose answer the model cannot know without calling it.
struct Vault(Arc<Mutex<Vec<Value>>>);

impl Tool for Vault {
    fn name(&self) -> &str {
        "vault_code"
    }
    fn description(&self) -> &str {
        "Look up the secret code of a vault by its name"
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "vault": { "type": "string" } },
            "required": ["vault"]
        })
    }
    fn run(&self, args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        self.0.lock().unwrap().push(args);
        Box::pin(async { ToolOutput::ok("The code is 7391") })
    }
}

async fn setup(
    name: &str,
    model: &str,
    gw: Arc<Real>,
    tools: Toolbox,
) -> (anybot_store::Db, Agent, i64, i64) {
    let (db, agent, bot, thread) = build(name, 1, gw, tools).await;
    let models = vec![BotModel {
        rank: 0,
        provider_id: 1,
        model: model.into(),
        thinking: "auto".into(),
    }];
    db.set_bot_models(bot, models).await.unwrap();
    (db, agent, bot, thread)
}

async fn bodies(db: &anybot_store::Db, thread: i64, kind: &str) -> Vec<Value> {
    let all = db.thread_history(thread).await.unwrap();
    all.into_iter()
        .filter(|e| e.data.kind == kind)
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

// FR-loop-1
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_turn_calls_a_tool_and_answers_with_its_result() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(Arc::new(Vault(seen.clone())));
    let (db, agent, _bot, thread) = setup("real-turn", Husky::MODEL, Real::husky(), tb).await;
    let ask = "What is the code of the vault named alpha? Use the vault_code tool, then tell me.";
    let sent = agent.send(thread, "c1".into(), ask.into(), SendMode::Queue);
    sent.await.unwrap();
    wait_for(&db, thread, "turn.ended", 1).await;
    let ended = bodies(&db, thread, "turn.ended").await.pop().unwrap();
    assert_eq!(ended["reason"], "done", "{ended}");
    assert_eq!(seen.lock().unwrap().len(), 1);
    assert!(
        seen.lock().unwrap()[0]
            .to_string()
            .to_lowercase()
            .contains("alpha")
    );
    let done = bodies(&db, thread, "text.done").await.pop().unwrap();
    assert!(done["text"].as_str().unwrap().contains("7391"), "{done}");
    assert!(ended["usage"]["input"].as_u64().unwrap() > 0, "{ended}");
    assert!(ended["usage"]["output"].as_u64().unwrap() > 0, "{ended}");
    assert!(ended["steps"].as_u64().unwrap() >= 2, "{ended}");
}

// FR-prov-13
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_picture_to_a_model_without_eyes_retries_without_it() {
    let gw = Real::husky();
    let (db, agent, _bot, thread) =
        setup("real-vision", Husky::MODEL, gw.clone(), Toolbox::empty()).await;
    let a = Attachment {
        id: "ff01".into(),
        name: "pixel.png".into(),
        bytes: PNG.len() as u64,
        mime: "image/png".into(),
        image: true,
    };
    db.add_attachment(a.clone(), PNG.to_vec()).await.unwrap();
    let file =
        json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": true, "mime": a.mime });
    let sent = agent.send_with(
        thread,
        "c1".into(),
        "What is in the attached picture? Answer briefly.".into(),
        SendMode::Queue,
        vec![file],
    );
    sent.await.unwrap();
    wait_for(&db, thread, "turn.ended", 1).await;
    let ended = bodies(&db, thread, "turn.ended").await.pop().unwrap();
    assert_eq!(ended["reason"], "done", "{ended}");
    // the first call carried the picture, the retry did not
    assert_eq!(*gw.pictures.lock().unwrap(), vec![true, false]);
    assert!(db.is_no_vision(1, Husky::MODEL).await.unwrap());
    let notes = bodies(&db, thread, "turn.note").await;
    assert!(
        notes
            .iter()
            .any(|n| n["text"].to_string().contains("note_no_vision"))
    );
    let done = bodies(&db, thread, "text.done").await.pop().unwrap();
    assert!(!done["text"].as_str().unwrap().trim().is_empty());
    // asked again, the model is known not to see: no picture is sent at all
    agent
        .send(thread, "c2".into(), "again".into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&db, thread, "turn.ended", 2).await;
    assert_eq!(
        gw.pictures.lock().unwrap().iter().filter(|p| **p).count(),
        1
    );
}

// FR-chat-8
#[tokio::test]
#[ignore = "real xAI Grok (costs a little); run by make check-all"]
async fn paid_xai_turn_sees_the_picture() {
    let gw = Real::grok();
    let (db, agent, _bot, thread) =
        setup("real-grok-vision", Xai::MODEL, gw.clone(), Toolbox::empty()).await;
    let a = Attachment {
        id: "ff02".into(),
        name: "red.png".into(),
        bytes: RED.len() as u64,
        mime: "image/png".into(),
        image: true,
    };
    db.add_attachment(a.clone(), RED.to_vec()).await.unwrap();
    let file =
        json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": true, "mime": a.mime });
    let ask = "What single colour is this picture? Answer with one word.";
    let sent = agent.send_with(thread, "c1".into(), ask.into(), SendMode::Queue, vec![file]);
    sent.await.unwrap();
    wait_for(&db, thread, "turn.ended", 1).await;
    let ended = bodies(&db, thread, "turn.ended").await.pop().unwrap();
    assert_eq!(ended["reason"], "done", "{ended}");
    // sent once, with the picture, and no "cannot see" fallback
    let notes = bodies(&db, thread, "turn.note").await;
    assert_eq!(*gw.pictures.lock().unwrap(), vec![true], "{notes:?}");
    assert!(!db.is_no_vision(1, Xai::MODEL).await.unwrap());
    let done = bodies(&db, thread, "text.done").await.pop().unwrap();
    // the answer may come in the language of the Bot's prompt (Grok said "紅")
    let said = done["text"].as_str().unwrap().to_lowercase();
    assert!(
        said.contains("red") || said.contains('紅') || said.contains('红'),
        "{done}"
    );
}

// FR-prov-13
#[tokio::test]
#[ignore = "real xAI Grok (costs a little); run by make check-all"]
async fn paid_xai_picture_too_small_is_an_error_not_blindness() {
    let gw = Real::grok();
    let (db, agent, _bot, thread) =
        setup("real-grok-small", Xai::MODEL, gw.clone(), Toolbox::empty()).await;
    let a = Attachment {
        id: "ff03".into(),
        name: "tiny.png".into(),
        bytes: TINY.len() as u64,
        mime: "image/png".into(),
        image: true,
    };
    db.add_attachment(a.clone(), TINY.to_vec()).await.unwrap();
    let file =
        json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": true, "mime": a.mime });
    let sent = agent.send_with(
        thread,
        "c1".into(),
        "colour?".into(),
        SendMode::Queue,
        vec![file],
    );
    sent.await.unwrap();
    wait_for(&db, thread, "turn.ended", 1).await;
    // one call, no retry without the picture, the model is not marked blind
    assert_eq!(*gw.pictures.lock().unwrap(), vec![true]);
    assert!(!db.is_no_vision(1, Xai::MODEL).await.unwrap());
    let ended = bodies(&db, thread, "turn.ended").await.pop().unwrap();
    assert_eq!(ended["reason"], "failed", "{ended}");
}
