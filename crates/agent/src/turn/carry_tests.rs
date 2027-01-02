//! Tests of the memory that goes with the prompt: pinned notes in the system message, and the chunks found for a message kept as they were.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_provider::Role;
use anybot_tools::{BoxFuture, Carried, Piece, PromptContext, Toolbox};
use serde_json::json;

use crate::test_support::build_with;
use crate::test_support::lp::L;
use crate::test_support::scripted::{Probe, Reply, Scripted, all_text, results_in};

fn piece(title: &str, body: &str) -> Piece {
    Piece {
        id: title.to_owned(),
        head: format!("〔{title}〕"),
        body: body.to_owned(),
    }
}

struct Fake {
    asked: AtomicUsize,
}

impl PromptContext for Fake {
    fn skills_index(&self, _bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async { String::new() })
    }

    fn memory_pinned(&self, _bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async { "〔關於你〕名字叫小明".to_owned() })
    }

    fn memory_for_message(&self, _bot: i64, _text: &str) -> BoxFuture<'_, Carried> {
        let n = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        Box::pin(async move {
            Carried {
                pieces: vec![piece(&format!("舊事{n}"), &format!("內容{n}"))],
                items: vec![json!({ "note_id": n, "title": format!("舊事{n}"), "place": 1 })],
            }
        })
    }
}

async fn rig(name: &str) -> (L, Arc<Fake>) {
    let gw = Scripted::new(|r| {
        let k = results_in(r);
        if k >= 1 {
            Reply::text("好")
        } else {
            Reply::calls(&[("c", "look", json!({}))])
        }
    });
    let fake = Arc::new(Fake {
        asked: AtomicUsize::new(0),
    });
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(Probe::new("look", |_| anybot_tools::ToolOutput::ok("ok")));
    let (db, agent, bot, thread) = build_with(name, 1, gw.clone(), tb, fake.clone()).await;
    (
        L {
            db,
            agent,
            bot,
            thread,
            gw,
        },
        fake,
    )
}

// FR-mem-17, FR-mem-18, FR-mem-19, NFR-mem-7
#[tokio::test]
async fn pinned_memory_is_in_the_system_message_and_each_message_keeps_what_was_found_for_it() {
    let (l, fake) = rig("carry-fixed").await;
    l.say("c1", "我叫什麼").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    l.say("c2", "再問一次").await;
    l.wait("turn.ended", 2).await;
    let steps = l.gw.steps();
    assert!(steps.len() >= 3, "two steps, then one more turn");
    for r in &steps {
        assert!(all_text(r, Role::System).contains("名字叫小明"));
    }
    let (first, second) = (&steps[0], &steps[1]);
    let memory_of = |r: &anybot_provider::Request| {
        all_text(r, Role::User)
            .lines()
            .filter(|l| l.contains("〔舊事"))
            .collect::<Vec<_>>()
            .join("|")
    };
    assert_eq!(
        memory_of(first),
        memory_of(second),
        "same text at every step of a turn"
    );
    let last = steps.last().unwrap();
    let text = all_text(last, Role::User);
    assert!(text.contains("〔舊事1〕") && text.contains("〔舊事2〕"));
    assert_eq!(
        fake.asked.load(Ordering::SeqCst),
        2,
        "once per message, never again"
    );
    assert_eq!(l.bodies("memory.carried").await.len(), 2);
}

// FR-mem-18, FR-mem-29
#[tokio::test]
async fn a_message_sent_while_the_bot_works_brings_memory_and_shows_it() {
    let gw = Scripted::new(|r| {
        if results_in(r) >= 1 {
            Reply::text("好")
        } else {
            Reply::calls(&[("c", "act", json!({}))])
        }
    });
    let fake = Arc::new(Fake {
        asked: AtomicUsize::new(0),
    });
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(Probe::slow("act", std::time::Duration::from_millis(600)));
    let (db, agent, bot, thread) =
        build_with("carry-interject", 1, gw.clone(), tb, fake.clone()).await;
    let l = L {
        db,
        agent,
        bot,
        thread,
        gw,
    };
    l.say("c1", "做").await;
    l.wait("tool.started", 1).await;
    l.agent
        .send(l.thread, "c2".into(), "等一下".into(), crate::SendMode::Now)
        .await
        .unwrap();
    l.wait("turn.ended", 1).await;
    assert_eq!(
        fake.asked.load(Ordering::SeqCst),
        2,
        "the first message and the interjection"
    );
    let kept = l.bodies("memory.carried").await;
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[1]["items"][0]["title"], "舊事2");
    let last =
        l.gw.steps()
            .last()
            .unwrap()
            .messages
            .last()
            .unwrap()
            .text_joined();
    assert!(last.contains("〔舊事2〕"), "{last}");
}

#[tokio::test]
async fn voice_chat_keeps_memory_but_omits_tools_skills_and_render_note() {
    struct FakeWithSkills;
    impl PromptContext for FakeWithSkills {
        fn skills_index(&self, _bot: i64) -> BoxFuture<'_, String> {
            Box::pin(async { "- deploy: deploy service".to_owned() })
        }
        fn memory_pinned(&self, _bot: i64) -> BoxFuture<'_, String> {
            Box::pin(async { "〔關於你〕名字叫小明".to_owned() })
        }
        fn memory_for_message(&self, _bot: i64, _text: &str) -> BoxFuture<'_, Carried> {
            Box::pin(async {
                Carried {
                    pieces: vec![piece("偏好", "喜歡簡短回答")],
                    items: vec![json!({ "note_id": 9, "title": "偏好", "place": 1 })],
                }
            })
        }
    }

    let gw = Scripted::new(|_| Reply::text("你好，小明！"));
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(Probe::new("look", |_| anybot_tools::ToolOutput::ok("ok")));
    let (db, agent, bot, thread) =
        build_with("carry-voice", 1, gw.clone(), tb, Arc::new(FakeWithSkills)).await;
    let l = L {
        db,
        agent,
        bot,
        thread,
        gw,
    };
    l.agent
        .send_chat(
            l.thread,
            "v1".into(),
            "嗨，你記得我嗎".into(),
            crate::SendMode::Queue,
            crate::SendOpts {
                voice: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    l.wait("turn.ended", 1).await;

    let steps = l.gw.steps();
    assert_eq!(steps.len(), 1);
    assert!(
        steps[0].tools.is_empty(),
        "voice turn must not offer tools: {:?}",
        steps[0].tools
    );
    let sys = steps[0]
        .messages
        .iter()
        .find(|m| m.role == Role::System)
        .map(|m| m.text_joined())
        .unwrap_or_default();
    assert!(sys.contains("〔關於你〕名字叫小明"), "{sys}");
    assert!(sys.contains(crate::words::VOICE_NOTE), "{sys}");
    // spoken answers have no WORK_RULES, so the note itself asks for plain words
    assert!(
        sys.contains("說白話，不用術語，不提工具、函式、參數的名字"),
        "{sys}"
    );
    assert!(!sys.contains("【做事的規則】"), "{sys}");
    assert!(!sys.contains("deploy service"), "{sys}");
    assert!(!sys.contains(crate::prompt::RENDER_NOTE), "{sys}");
    let user_msg = all_text(&steps[0], Role::User);
    assert!(user_msg.contains("〔偏好〕\n喜歡簡短回答"), "{user_msg}");
}
