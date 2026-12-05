//! Whole turns through the real model husky (run by `make check-all`).

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use anybot_provider::husky::Husky;
use anybot_provider::{Backoff, Event, Message, OpenAi, ProviderError, Request, Timeouts};
use anybot_store::{Attachment, BotModel};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput, Toolbox};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::test_support::{build, wait_for};
use crate::{Agent, Gateway, SendMode};

/// A 1x1 PNG, a real picture.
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
    fn new() -> Arc<Self> {
        let h = match Husky::load() {
            Ok(h) => h,
            Err(e) => unreachable!("{e}"),
        };
        let client = match OpenAi::new(&h.url, Some(h.key), Timeouts::default(), Backoff::default())
        {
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

async fn setup(name: &str, gw: Arc<Real>, tools: Toolbox) -> (anybot_store::Db, Agent, i64, i64) {
    let (db, agent, bot, thread) = build(name, 1, gw, tools).await;
    let models = vec![BotModel {
        rank: 0,
        provider_id: 1,
        model: Husky::MODEL.into(),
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
async fn husky_real_turn_calls_a_tool_and_answers_with_its_result() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(Arc::new(Vault(seen.clone())));
    let (db, agent, _bot, thread) = setup("real-turn", Real::new(), tb).await;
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
async fn husky_real_picture_to_a_model_without_eyes_retries_without_it() {
    let gw = Real::new();
    let (db, agent, _bot, thread) = setup("real-vision", gw.clone(), Toolbox::empty()).await;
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
