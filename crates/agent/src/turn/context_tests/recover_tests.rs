//! Tests of the ways out when a conversation is too long or too slow
//! (FR-loop-14), and of old tool results when another model takes over
//! (FR-loop-15).

use anybot_provider::{ErrorKind, Message, Part, Request};
use anybot_store::{Attachment, BotModel};
use serde_json::{Value, json};

use super::big;
use crate::SendMode;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, is_aside, results_in};

const PNG: [u8; 12] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4];

/// Say something with a picture.
async fn say_with_picture(l: &L, cid: &str, text: &str) {
    let a = Attachment {
        id: "aa01".into(),
        name: "圖.png".into(),
        bytes: PNG.len() as u64,
        mime: "image/png".into(),
        image: true,
    };
    l.db.add_attachment(a.clone(), PNG.to_vec()).await.unwrap();
    let file =
        json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": true, "mime": a.mime });
    l.agent
        .send_with(
            l.thread,
            cid.into(),
            text.into(),
            SendMode::Queue,
            vec![file],
        )
        .await
        .unwrap();
}

fn sees_picture(r: &Request) -> bool {
    r.messages.iter().any(Message::has_image)
}

async fn notes(l: &L) -> Vec<String> {
    let bodies = l.bodies("turn.note").await;
    bodies
        .iter()
        .map(|b| b["text"].as_str().unwrap().to_owned())
        .collect()
}

/// The tool results of a request, in order.
fn results(r: &Request) -> Vec<String> {
    r.messages
        .iter()
        .flat_map(|m| &m.content)
        .filter_map(|p| match p {
            Part::ToolResult { content, .. } => Some(content.clone()),
            _ => None,
        })
        .collect()
}

fn collapsed(result: &str) -> bool {
    result.contains("結果已收起，編號 #")
}

/// `n` tool calls, then `last` decides.
fn after_steps(
    n: usize,
    last: impl Fn(&Request) -> Reply + Send + Sync + 'static,
) -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    move |r| {
        let k = results_in(r);
        if is_aside(r) {
            Reply::summary("目標：測試")
        } else if k < n {
            Reply::calls(&[("c", "look", json!({ "n": k }))])
        } else {
            last(r)
        }
    }
}

// FR-loop-14
#[tokio::test]
async fn too_long_with_a_picture_drops_the_picture_first_and_answers() {
    let l = lp(
        "ctx-long-picture",
        vec![big(500)],
        None,
        after_steps(9, |r| {
            if sees_picture(r) {
                Reply::fail(ErrorKind::ContextTooLong)
            } else {
                Reply::text("看完了")
            }
        }),
    )
    .await;
    say_with_picture(&l, "c1", "看圖做事").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let said = notes(&l).await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("note_too_long_images"), "{said:?}");
    // the cheapest way out was enough: nothing the Bot read was taken away
    assert!(l.bodies("context.collapsed").await.is_empty());
    assert!(l.bodies("context.summary").await.is_empty());
    let steps = l.gw.steps();
    assert!(sees_picture(&steps[steps.len() - 2]) && !sees_picture(&steps[steps.len() - 1]));
    // the picture was too much for this conversation; the model itself can see
    let model = &l.db.get_bot_models(l.bot).await.unwrap()[0];
    assert!(
        !l.db
            .is_no_vision(model.provider_id, &model.model)
            .await
            .unwrap()
    );
}

/// Fails for a moment while the old results are still whole.
fn slow_while_whole(r: &Request) -> Reply {
    if results(r).iter().any(|t| collapsed(t)) {
        Reply::text("這次答得出來")
    } else {
        Reply::fail(ErrorKind::Temporary)
    }
}

// FR-loop-14
#[tokio::test]
async fn a_long_conversation_the_model_is_slow_on_is_shortened_and_asked_again() {
    let l = lp(
        "ctx-slow-long",
        vec![big(1500)],
        None,
        after_steps(9, slow_while_whole),
    )
    .await;
    // over the start line and never shortened ahead of time (the batch is the whole window)
    l.tune(|t| {
        t.window = 12_000;
        t.start_pct = 20;
        t.stop_pct = 1000;
        t.collapse_batch_pct = 1000;
        t.keep = 2;
    });
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done", "{:?}", l.ended().await);
    let said = notes(&l).await;
    assert!(
        said.iter().any(|n| n.contains("note_too_long_collapse")),
        "{said:?}"
    );
}

// FR-loop-14
#[tokio::test]
async fn a_short_conversation_that_fails_for_a_moment_is_not_shortened() {
    let l = lp(
        "ctx-slow-short",
        vec![big(1500)],
        None,
        after_steps(9, slow_while_whole),
    )
    .await;
    l.tune(|t| t.keep = 2);
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let end = l.ended().await;
    assert_eq!(
        (end["reason"].as_str(), end["error_kind"].as_str()),
        (Some("failed"), Some("temporary"))
    );
    assert!(l.bodies("context.collapsed").await.is_empty());
}

fn model(l_provider: i64, name: &str, rank: i64) -> BotModel {
    BotModel {
        rank,
        provider_id: l_provider,
        model: name.into(),
        thinking: "auto".into(),
    }
}

/// The requests one model was sent for its steps.
fn asked(l: &L, name: &str) -> Vec<Request> {
    let mut steps = l.gw.steps();
    steps.retain(|r| r.model == name);
    steps
}

// FR-loop-15
#[tokio::test]
async fn the_old_results_are_collapsed_when_the_bot_has_another_model() {
    let l = lp(
        "ctx-model-changed",
        vec![big(900)],
        None,
        after_steps(5, |_| Reply::text("好")),
    )
    .await;
    l.tune(|t| t.keep = 2);
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    l.say("c2", "同一個模型").await;
    l.wait("turn.ended", 2).await;
    l.idle().await;
    let same = asked(&l, "m0").pop().unwrap();
    assert!(
        !results(&same).iter().any(|t| collapsed(t)),
        "the same model reads its history as it was"
    );
    let provider = l.db.get_bot_models(l.bot).await.unwrap()[0].provider_id;
    l.db.set_bot_models(l.bot, vec![model(provider, "other", 0)])
        .await
        .unwrap();
    l.say("c3", "換了模型").await;
    l.wait("turn.ended", 3).await;
    let first = asked(&l, "other").remove(0);
    let read = results(&first);
    assert_eq!(read.len(), 5);
    assert!(read.iter().all(|t| collapsed(t)));
}

// FR-loop-15
#[tokio::test]
async fn the_old_results_are_collapsed_when_a_fallback_takes_over_in_the_middle() {
    let l = lp(
        "ctx-fallback-mid",
        vec![big(900)],
        None,
        after_steps(6, |r| {
            if r.model == "m0" {
                Reply::fail(ErrorKind::Temporary)
            } else {
                Reply::text("備用的接著做完")
            }
        }),
    )
    .await;
    l.tune(|t| t.keep = 2);
    let provider = l.db.get_bot_models(l.bot).await.unwrap()[0].provider_id;
    let both = vec![model(provider, "m0", 0), model(provider, "backup", 1)];
    l.db.set_bot_models(l.bot, both).await.unwrap();
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let main = asked(&l, "m0").pop().unwrap();
    assert!(!results(&main).iter().any(|t| collapsed(t)));
    let backup = results(&asked(&l, "backup")[0]);
    assert_eq!(backup.len(), 6);
    assert!(collapsed(&backup[0]), "the first result is a note");
    assert!(
        !collapsed(&backup[5]),
        "the newest result stays whole for the next model"
    );
    let switched: Vec<Value> = l.bodies("model.switched").await;
    assert_eq!(switched.len(), 1);
}

// FR-loop-15
#[tokio::test]
async fn a_fallback_that_reads_less_is_summed_up_for_by_its_own_window() {
    let l = lp("ctx-fallback-window", vec![big(3000)], None, |r| {
        let k = results_in(r);
        if is_aside(r) {
            Reply::summary("目標：測試")
        } else if k == 4 && r.model.starts_with("gemini") {
            Reply::fail(ErrorKind::Temporary)
        } else if k < 6 {
            Reply::calls(&[("c", "look", json!({ "n": k }))])
        } else {
            Reply::text("備用的接著做完")
        }
    })
    .await;
    // too little to sum up for the first model, far over the line for the second
    l.tune(|t| {
        t.start_pct = 2;
        t.stop_pct = 3;
        t.keep = 4;
    });
    let provider = l.db.get_bot_models(l.bot).await.unwrap()[0].provider_id;
    let both = vec![
        model(provider, "gemini-3-pro", 0),
        model(provider, "backup", 1),
    ];
    l.db.set_bot_models(l.bot, both).await.unwrap();
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let kinds = l.kinds().await;
    let first = |kind: &str| kinds.iter().position(|k| k == kind);
    let (switched, summary) = (first("model.switched"), first("context.summary"));
    assert!(switched.is_some() && summary > switched, "{kinds:?}");
}
