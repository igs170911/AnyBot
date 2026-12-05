//! A real model that cannot see (husky) with a real one that can (Grok) as its fallback: costs a little, run by
//! `make paid`.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use anybot_provider::husky::{Husky, Xai};
use anybot_provider::{Backoff, Event, Message, OpenAi, ProviderError, Request, Timeouts};
use anybot_store::{Attachment, BotModel};
use anybot_tools::Toolbox;
use serde_json::json;
use tokio::sync::mpsc;

use crate::test_support::{build, wait_for};
use crate::{Gateway, SendMode};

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

/// Provider 1 is husky, provider 2 is Grok; remembers (provider, carried a picture) of every call.
struct Pair {
    husky: OpenAi,
    grok: OpenAi,
    calls: Mutex<Vec<(i64, bool)>>,
}

impl Gateway for Pair {
    fn chat(
        &self,
        provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        if req.max_tokens.is_none() {
            let has = req.messages.iter().any(Message::has_image);
            self.calls.lock().unwrap().push((provider_id, has));
        }
        let client = if provider_id == 2 {
            &self.grok
        } else {
            &self.husky
        };
        Box::pin(async move { Ok(client.chat(&req)) })
    }
}

fn client(url: &str, key: String) -> OpenAi {
    match OpenAi::new(url, Some(key), Timeouts::default(), Backoff::default()) {
        Ok(c) => c,
        Err(e) => unreachable!("{e:?}"),
    }
}

// FR-prov-13
#[tokio::test]
#[ignore = "real husky and xAI Grok (costs a little); run by make paid"]
async fn paid_xai_describes_the_picture_for_a_husky_main() {
    let (Ok(h), Ok(x)) = (Husky::load(), Xai::load()) else {
        unreachable!("husky and xAI are not set up")
    };
    let gw = Arc::new(Pair {
        husky: client(&h.url, h.key),
        grok: client(&x.url, x.key),
        calls: Mutex::default(),
    });
    let (db, agent, bot, thread) = build("paid-describe", 2, gw.clone(), Toolbox::empty()).await;
    let models = [(1, Husky::MODEL), (2, Xai::MODEL)];
    let rows = models.iter().enumerate().map(|(i, (p, m))| BotModel {
        rank: i as i64,
        provider_id: *p,
        model: (*m).into(),
        thinking: "auto".into(),
    });
    db.set_bot_models(bot, rows.collect()).await.unwrap();
    let a = Attachment {
        id: "fd01".into(),
        name: "red.png".into(),
        bytes: RED.len() as u64,
        mime: "image/png".into(),
        image: true,
    };
    db.add_attachment(a.clone(), RED.to_vec()).await.unwrap();
    let file =
        json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": true, "mime": a.mime });
    let ask = "What single colour is the attached picture? Answer with one word.";
    let sent = agent.send_with(thread, "c1".into(), ask.into(), SendMode::Queue, vec![file]);
    sent.await.unwrap();
    wait_for(&db, thread, "turn.ended", 1).await;
    let all = db.thread_history(thread).await.unwrap();
    let of = |kind: &str| -> Vec<serde_json::Value> {
        all.iter()
            .filter(|e| e.data.kind == kind)
            .map(|e| serde_json::from_str(&e.data.body).unwrap())
            .collect()
    };
    let ended = of("turn.ended").pop().unwrap();
    assert_eq!(ended["reason"], "done", "{ended}");
    // husky was sent the picture and refused it, Grok was sent it once, husky answered from the words
    let calls = gw.calls.lock().unwrap().clone();
    assert_eq!(calls, vec![(1, true), (2, true), (1, false)], "{calls:?}");
    assert!(
        of("model.call")
            .iter()
            .any(|c| c["purpose"] == "describe_image" && c["error_kind"].is_null())
    );
    let done = of("text.done").pop().unwrap();
    assert!(
        done["text"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("red"),
        "{done}"
    );
}
