//! Tests of group rounds: speakers, @names, hand-offs, models, stop.

use std::sync::Arc;
use std::time::Duration;

use anybot_provider::{Part, Request, Role};
use anybot_store::{BotModel, Db, NewBot, NewProvider};

use super::mentions;
use crate::SendMode;
use crate::projection::Item;
use crate::test_support::{Fake, Step, kinds, temp_db, wait_for};
use crate::{Agent, Gateway};

struct Chat {
    db: Db,
    fake: Arc<Fake>,
    agent: Agent,
    thread: i64,
    /// Member ids, provider ids are 1, 2, 3 in the same order.
    members: Vec<i64>,
}

const NAMES: [&str; 3] = ["甲", "乙", "丙"];

async fn chat(name: &str) -> Chat {
    let db = temp_db(name);
    let fake = Arc::new(Fake::default());
    let gateway: Arc<dyn Gateway> = fake.clone();
    let agent = Agent::new(db.clone(), gateway);
    let mut members = Vec::new();
    for (i, n) in NAMES.iter().enumerate() {
        let p = db
            .add_provider(NewProvider::api(
                format!("服務{i}"),
                "openai",
                "http://127.0.0.1:1",
            ))
            .await
            .unwrap();
        let bot = db
            .create_bot(NewBot {
                name: (*n).into(),
                description: String::new(),
                instructions: format!("我是{n}的指示"),
                face: anybot_core::face_from_name(n),
                pinned: true,
                sort: None,
                group_id: None,
            })
            .await
            .unwrap();
        let model = BotModel {
            rank: 0,
            provider_id: p.id,
            model: format!("model-{n}"),
            thinking: "auto".into(),
        };
        db.set_bot_models(bot.id, vec![model]).await.unwrap();
        members.push(bot.id);
    }
    let group = db.create_group_chat(None, None).await.unwrap();
    let thread = db.thread_for_bot(group.id).await.unwrap().unwrap().id;
    Chat {
        db,
        fake,
        agent,
        thread,
        members,
    }
}

impl Chat {
    async fn say(&self, text: &str) {
        let r = self
            .agent
            .send(self.thread, "c1".into(), text.into(), SendMode::Queue)
            .await;
        r.unwrap();
    }

    /// Speakers of the answers so far, as names.
    async fn speakers(&self) -> Vec<String> {
        let page = self.agent.messages(self.thread, None, 100).await.unwrap();
        page.items
            .iter()
            .filter_map(|i| match i {
                Item::Bot { speaker, .. } => *speaker,
                _ => None,
            })
            .map(|id| {
                let at = self.members.iter().position(|m| *m == id).unwrap();
                NAMES[at].to_owned()
            })
            .collect()
    }

    async fn wait_idle(&self) {
        for _ in 0..400 {
            if !self.agent.is_running(self.thread) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        unreachable!("still running");
    }
}

fn texts(req: &Request, role: Role) -> Vec<String> {
    req.messages
        .iter()
        .filter(|m| m.role == role)
        .flat_map(|m| m.content.iter())
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn mentions_come_in_order_of_appearance_once_each() {
    let names = vec![
        (1, "甲".to_owned()),
        (2, "乙".to_owned()),
        (3, "Ann".to_owned()),
    ];
    assert_eq!(mentions("@乙 你看，@甲 也看 @乙", &names), vec![2, 1]);
    assert_eq!(mentions("hi @ann!", &names), vec![3]);
    assert!(mentions("沒有人 @誰", &names).is_empty());
    assert!(mentions("a@b", &names).is_empty());
}

#[tokio::test]
async fn without_a_mention_every_member_answers_in_order() {
    let c = chat("group-all").await;
    c.fake.script(1, vec![Step::Text("我是甲"), Step::Done]);
    c.say("大家好").await;
    wait_for(&c.db, c.thread, "turn.ended", 3).await;
    c.wait_idle().await;
    assert_eq!(c.speakers().await, ["甲", "乙", "丙"]);
    let page = c.agent.messages(c.thread, None, 100).await.unwrap();
    let places: Vec<_> = page
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Bot { nth, total, .. } => Some((*nth, *total)),
            _ => None,
        })
        .collect();
    assert_eq!(
        places,
        [(Some(1), Some(3)), (Some(2), Some(3)), (Some(3), Some(3))]
    );
    // the second member's prompt carries the first one's answer
    let calls = c.fake.calls();
    let second = &calls.iter().find(|(p, _)| *p == 2).unwrap().1;
    let system = texts(second, Role::System).join("");
    assert!(system.contains("我是乙的指示"));
    assert!(system.contains("你在群組聊天「群組聊天」裡，成員有：甲、乙、丙。你是 乙"));
    assert!(system.contains("你要回答的是使用者"));
    assert!(system.contains("只有真的要請另一位成員接手時"));
    let users = texts(second, Role::User);
    assert!(users.contains(&"【使用者】大家好".to_owned()));
    assert!(users.contains(&"【甲】我是甲".to_owned()));
    // a member's own answer is an assistant message
    assert!(texts(second, Role::Assistant).is_empty());
}

#[tokio::test]
async fn only_the_named_member_answers() {
    let c = chat("group-named").await;
    c.say("@乙 你看").await;
    wait_for(&c.db, c.thread, "turn.ended", 1).await;
    c.wait_idle().await;
    assert_eq!(c.speakers().await, ["乙"]);
}

#[tokio::test]
async fn an_answer_naming_another_member_hands_over() {
    let c = chat("group-handoff").await;
    c.fake.script(
        1,
        vec![
            Step::Text("我講完了\n\n@丙 @甲 交給你們補充（自己不算）"),
            Step::Done,
        ],
    );
    c.say("@甲 開始").await;
    wait_for(&c.db, c.thread, "turn.ended", 2).await;
    c.wait_idle().await;
    assert_eq!(c.speakers().await, ["甲", "丙"]);
}

/// 2026-12-02 使用者回報：被點名的成員開頭寫「@另一位 好」就被當成交棒。
#[tokio::test]
async fn an_at_name_in_passing_is_not_a_hand_off() {
    let c = chat("group-passing").await;
    c.fake.script(
        1,
        vec![
            Step::Text("@乙 好，我來講微積分\n\n極限是基礎，@丙 之前也提過。"),
            Step::Done,
        ],
    );
    c.say("@甲 講解一下微積分").await;
    wait_for(&c.db, c.thread, "turn.ended", 1).await;
    c.wait_idle().await;
    assert_eq!(c.speakers().await, ["甲"]);
}

#[test]
fn only_the_last_line_can_hand_over() {
    use super::handoff_line;
    assert_eq!(handoff_line("說明\n\n@丙 接著講\n\n"), "@丙 接著講");
    assert_eq!(handoff_line("說明\n極限是基礎，@丙 之前也提過。"), "");
    assert_eq!(handoff_line("@乙 好，我來講\n內容"), "");
    assert_eq!(handoff_line(""), "");
}

#[tokio::test]
async fn hand_offs_stop_after_eight_with_a_note() {
    let c = chat("group-cap").await;
    c.fake.script(1, vec![Step::Text("@乙"), Step::Done]);
    c.fake.script(2, vec![Step::Text("@甲"), Step::Done]);
    c.say("@甲 開始").await;
    wait_for(&c.db, c.thread, "chat.notice", 1).await;
    c.wait_idle().await;
    // the first answer plus eight hand-offs
    assert_eq!(c.speakers().await.len(), 9);
    let page = c.agent.messages(c.thread, None, 100).await.unwrap();
    let last = page.items.last().unwrap();
    assert!(matches!(last, Item::Notice { text, .. } if text.contains("note_handoff_limit")));
}

#[tokio::test]
async fn each_member_uses_its_own_model() {
    let c = chat("group-models").await;
    c.say("大家好").await;
    wait_for(&c.db, c.thread, "turn.ended", 3).await;
    let seen: Vec<String> = c
        .fake
        .calls()
        .iter()
        .map(|(_, r)| r.model.clone())
        .collect();
    assert_eq!(seen, ["model-甲", "model-乙", "model-丙"]);
}

#[tokio::test]
async fn stopping_the_first_answer_stops_the_whole_round() {
    let c = chat("group-stop").await;
    c.fake.script(1, vec![Step::Text("半"), Step::Hang]);
    c.say("大家好").await;
    while c
        .db
        .turn_deltas(c.thread, 1, u64::MAX)
        .await
        .unwrap()
        .is_empty()
    {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(c.agent.stop(c.thread));
    wait_for(&c.db, c.thread, "turn.ended", 1).await;
    c.wait_idle().await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let k = kinds(&c.db, c.thread).await;
    assert_eq!(k.iter().filter(|k| *k == "turn.started").count(), 1);
    assert_eq!(c.fake.calls().len(), 1);
}

#[tokio::test]
async fn the_title_is_made_with_the_first_members_model() {
    let c = chat("group-title").await;
    // the summary model is the first member's setting
    c.db.set_setting(
        "bot.summary_model",
        anybot_store::Target::Bot(c.members[0]),
        "model-甲".into(),
        "t",
    )
    .await
    .unwrap();
    c.say("@乙 你看").await;
    wait_for(&c.db, c.thread, "thread.titled", 1).await;
    // 乙 answered, but the group has no model: the first member's is used
    let titles = c.fake.title_calls();
    assert_eq!(titles[0].1.model, "model-甲");
}

// FR-chat-19
#[tokio::test]
async fn regenerate_redoes_only_the_last_member() {
    let c = chat("group-regen").await;
    c.say("大家好").await;
    wait_for(&c.db, c.thread, "turn.ended", 3).await;
    c.wait_idle().await;
    let before = c.fake.calls().len();
    c.fake.script(3, vec![Step::Text("丙再說一次"), Step::Done]);
    c.agent.regenerate(c.thread).await.unwrap();
    wait_for(&c.db, c.thread, "turn.ended", 4).await;
    c.wait_idle().await;
    // one more call, made with the last member's own model
    let calls = c.fake.calls();
    assert_eq!(calls.len(), before + 1);
    assert_eq!(calls[before].1.model, "model-丙");
    // the first two members answered once; the last one has two versions
    let page = c.agent.messages(c.thread, None, 100).await.unwrap();
    let bots: Vec<&Item> = page
        .items
        .iter()
        .filter(|i| matches!(i, Item::Bot { .. }))
        .collect();
    assert_eq!(bots.len(), 3);
    assert_eq!(c.speakers().await, ["甲", "乙", "丙"]);
    match bots[2] {
        Item::Bot {
            text,
            versions,
            nth,
            total,
            ..
        } => {
            assert_eq!(text, "丙再說一次");
            assert_eq!(versions.len(), 1);
            assert_eq!((*nth, *total), (Some(3), Some(3)));
        }
        other => unreachable!("{other:?}"),
    }
    // the earlier members' answers stay in its prompt, the old one does not
    let users = texts(&calls[before].1, Role::User);
    assert!(users.iter().any(|t| t.starts_with("【甲】")));
    assert!(users.iter().any(|t| t.starts_with("【乙】")));
    assert!(texts(&calls[before].1, Role::Assistant).is_empty());
}

#[tokio::test]
async fn resend_in_a_group_runs_the_round_normally() {
    let c = chat("group-resend").await;
    c.db.append(crate::test_support::ev(
        c.thread,
        None,
        "chat.user",
        &serde_json::json!({ "text": "沒人回" }),
    ))
    .await
    .unwrap();
    c.agent.resend(c.thread).await.unwrap();
    wait_for(&c.db, c.thread, "turn.ended", 3).await;
    c.wait_idle().await;
    assert_eq!(c.speakers().await, ["甲", "乙", "丙"]);
}
