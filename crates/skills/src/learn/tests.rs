//! Tests of looking back: a fake model answers, the events are written by hand.

use std::sync::Mutex;

use anybot_store::NewEvent;
use anybot_tools::BoxFuture;
use anybot_tools::test_support::{Setup, setup};
use serde_json::json;

use super::*;

/// A model that gives one answer (or fails) and keeps what it was asked.
#[derive(Default)]
struct Model {
    answer: Mutex<Option<String>>,
    asked: Mutex<Vec<String>>,
}

impl ModelAsk for Model {
    fn ask(
        &self,
        _bot: i64,
        _system: &str,
        user: &str,
    ) -> BoxFuture<'_, std::result::Result<String, String>> {
        self.asked.lock().unwrap().push(user.to_owned());
        let a = self.answer.lock().unwrap().clone();
        Box::pin(async move { a.ok_or_else(|| "no model".to_owned()) })
    }
}

struct Rig {
    s: Setup,
    model: Arc<Model>,
    learn: Learner,
}

async fn rig(name: &str, answer: Option<&str>) -> Rig {
    let s = setup(&format!("learn-{name}"), 0).await;
    let model = Arc::new(Model::default());
    *model.answer.lock().unwrap() = answer.map(str::to_owned);
    let learn = Learner::new(s.db.clone(), model.clone());
    Rig { s, model, learn }
}

impl Rig {
    async fn ev(&self, kind: &str, body: Value) -> u64 {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(self.s.bot);
        e.thread_id = Some(self.s.thread);
        self.s.db.append(e).await.unwrap()
    }

    /// One turn: the person asks, the Bot uses `tools` (name, url, outcome), answers, it ends.
    async fn turn(&self, ask: &str, tools: &[(&str, &str, &str)], end: &str) {
        self.ev("chat.user", json!({ "text": ask })).await;
        self.ev("turn.started", json!({})).await;
        for (i, (name, url, outcome)) in tools.iter().enumerate() {
            let id = format!("{ask}-{i}");
            let args = json!({ "action": "navigate", "url": url });
            self.ev("tool.call", json!({ "id": id, "name": name, "args": args }))
                .await;
            self.ev(
                "tool.finished",
                json!({ "id": id, "name": name, "outcome": outcome, "text": "ok", "duration_ms": 5 }),
            )
            .await;
        }
        self.ev("text.done", json!({ "text": "好了" })).await;
        self.ev("turn.ended", json!({ "reason": end, "usage": {} }))
            .await;
    }

    async fn noted(&self) -> Vec<Value> {
        let all = self
            .s
            .db
            .thread_range(self.s.thread, 1, u64::MAX)
            .await
            .unwrap();
        all.iter()
            .filter(|e| e.data.kind == "memory.noted")
            .map(|e| serde_json::from_str(&e.data.body).unwrap())
            .collect()
    }
}

const SHOP: &str = "https://www.shop.example/signup";

fn five(outcome: &'static str) -> Vec<(&'static str, &'static str, &'static str)> {
    vec![("browser", SHOP, outcome); 5]
}

const DRAFT: &str = r###"好的：{"name":"shop 註冊","description":"shop.example：註冊新帳號時用","instructions":"## 步驟\n1. 按「註冊」\n## 陷阱\n（還沒有）","why":"學會在 shop 註冊"}"###;

// M4-29.1, FR-rule-15
#[tokio::test]
async fn a_finished_job_of_five_steps_is_learned_into_the_library() {
    let r = rig("offer", Some(DRAFT)).await;
    r.turn("幫我在 shop 註冊", &five("done"), "done").await;
    let id = r.learn.look_back(r.s.thread).await.unwrap().unwrap();
    // M4-29.5: no card, it is in the library at once, as the Bot's, and the Bot knows it
    let row = r.s.db.skill_get(id).await.unwrap().unwrap();
    assert_eq!(
        (row.name.as_str(), row.source.as_str()),
        ("shop 註冊", "bot")
    );
    let knows = index::offered(&r.s.db, r.s.bot).await;
    assert!(knows.iter().any(|s| s.id == id));
    let noted = r.noted().await;
    let item = &noted[0]["items"][0];
    assert_eq!(
        (item["action"].as_str(), item["note_id"].as_i64()),
        (Some("skill"), Some(id))
    );
    // the model saw what was said and every step
    let asked = r.model.asked.lock().unwrap()[0].clone();
    assert!(
        asked.contains("幫我在 shop 註冊") && asked.contains("5. browser"),
        "{asked}"
    );
    // the same stretch is not looked at twice
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    assert_eq!(r.model.asked.lock().unwrap().len(), 1);
}

// M4-29.1
#[tokio::test]
async fn too_few_steps_a_stopped_turn_or_its_own_offer_are_not_looked_at() {
    let r = rig("not", Some(DRAFT)).await;
    // three steps, then a turn that only talks: the job is over and too small
    r.turn("看一下", &[("browser", SHOP, "done"); 3], "done")
        .await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    r.turn("謝謝", &[], "done").await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    // stopped: waits; failed steps do not count
    r.turn("再做", &five("done"), "stopped").await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    assert!(r.model.asked.lock().unwrap().is_empty());
    let s = read(&[]);
    assert_eq!(s.verdict(), Verdict::Wait);
    let r2 = rig("saved", Some(DRAFT)).await;
    r2.turn("存起來", &five("done"), "done").await;
    r2.ev(
        "tool.call",
        json!({ "id": "x", "name": "save_skill", "args": {} }),
    )
    .await;
    assert_eq!(r2.learn.look_back(r2.s.thread).await.unwrap(), None);
    let r3 = rig("failed", Some(DRAFT)).await;
    r3.turn("做", &five("failed"), "done").await;
    assert_eq!(r3.learn.look_back(r3.s.thread).await.unwrap(), None);
    assert!(r3.model.asked.lock().unwrap().is_empty());
}

// M4-29.1
#[tokio::test]
async fn a_job_over_two_turns_is_one_and_a_skip_is_remembered() {
    let r = rig("two", Some(r#"{"skip":true}"#)).await;
    r.turn("開始", &[("browser", SHOP, "done"); 3], "done")
        .await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    r.turn("繼續", &[("computer", SHOP, "done"); 2], "done")
        .await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    assert_eq!(r.model.asked.lock().unwrap().len(), 1);
    assert!(r.noted().await.is_empty());
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    assert_eq!(r.model.asked.lock().unwrap().len(), 1);
}

// M4-29.1
#[tokio::test]
async fn no_model_leaves_the_job_for_the_next_look() {
    let r = rig("nomodel", None).await;
    r.turn("幫我", &five("done"), "done").await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    *r.model.answer.lock().unwrap() = Some(DRAFT.to_owned());
    assert!(r.learn.look_back(r.s.thread).await.unwrap().is_some());
}

// M4-29.1
#[tokio::test]
async fn the_skill_of_the_same_site_is_shown_and_the_same_name_updates_it() {
    let r = rig("update", Some(DRAFT)).await;
    let old = save::skill_md("shop 註冊", "shop.example：註冊時用", "## 步驟\n舊的做法");
    let id = pending::stage(
        &r.s.db,
        "bot",
        "1",
        None,
        vec![Incoming::new("SKILL.md", old)],
    )
    .await
    .unwrap();
    pending::install(&r.s.db, id).await.unwrap();
    r.turn("再註冊一個", &five("done"), "done").await;
    let new = r.learn.look_back(r.s.thread).await.unwrap().unwrap();
    let asked = r.model.asked.lock().unwrap()[0].clone();
    assert!(asked.contains("舊的做法"), "{asked}");
    assert_eq!(new, id_of(&r, "shop 註冊").await);
    let row = r.s.db.skill_get(new).await.unwrap().unwrap();
    assert_eq!(row.version, 2);
    let item = r.noted().await[0]["items"][0].clone();
    assert_eq!(
        (item["version"].as_i64(), item["before"].as_i64()),
        (Some(2), Some(1))
    );
}

async fn id_of(r: &Rig, name: &str) -> i64 {
    r.s.db.skill_by_name(name).await.unwrap().unwrap().id
}

// M4-29.5, INV-evo-3
#[tokio::test]
async fn a_skill_the_person_brought_is_never_written_over_and_makes_a_proposal_card() {
    let r = rig("theirs", Some(DRAFT)).await;
    let old = save::skill_md("shop 註冊", "shop.example：我自己的", "## 步驟\n我的做法");
    let id = pending::stage(
        &r.s.db,
        "upload",
        "x.zip",
        None,
        vec![Incoming::new("SKILL.md", old)],
    )
    .await
    .unwrap();
    pending::install(&r.s.db, id).await.unwrap();
    r.turn("再註冊一個", &five("done"), "done").await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    let row = r.s.db.skill_by_name("shop 註冊").await.unwrap().unwrap();
    assert_eq!((row.version, row.source.as_str()), (1, "upload"));
    let noted = r.noted().await;
    assert_eq!(noted.len(), 1);
    let item = &noted[0]["items"][0];
    assert_eq!(
        (
            item["action"].as_str(),
            item["before"].as_i64(),
            item["version"].as_i64()
        ),
        (Some("skill_propose"), Some(1), Some(2))
    );
    let pending_id = item["note_id"].as_i64().unwrap();
    let card = pending::card(&r.s.db, pending_id).await.unwrap().unwrap();
    assert_eq!(card.pending.name, "shop 註冊");
    assert_eq!(card.update.unwrap().from, 1);
}

// M4-29.1
#[tokio::test]
async fn the_turn_end_looks_back_after_the_quiet_time() {
    let r = rig("curator", Some(DRAFT)).await;
    let learn = r.learn.clone().with_idle(Duration::from_millis(20));
    r.turn("幫我", &five("done"), "done").await;
    learn.turn_ended(r.s.bot, r.s.thread);
    for _ in 0..100 {
        if !r.noted().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(r.noted().await.len(), 1);
}

// M4-29.1
#[test]
fn the_answer_parses_or_says_skip() {
    assert_eq!(parse(r#"{"skip":true}"#), None);
    assert_eq!(parse("沒有 JSON"), None);
    assert_eq!(parse(r#"{"name":"a","description":"d"}"#), None);
    let d = parse(DRAFT).unwrap();
    assert_eq!(
        (d.name.as_str(), d.why.as_str()),
        ("shop 註冊", "學會在 shop 註冊")
    );
}

// INV-evo-2
#[tokio::test]
async fn unverified_turns_do_not_install_skills_until_verified() {
    let r = rig("unverified-gate", Some(DRAFT)).await;
    r.ev("chat.user", json!({ "text": "幫我在 shop 註冊" }))
        .await;
    r.ev("turn.started", json!({})).await;
    for i in 0..5 {
        let id = format!("u-{i}");
        let args = json!({ "action": "navigate", "url": SHOP });
        r.ev(
            "tool.call",
            json!({ "id": id, "name": "browser", "args": args }),
        )
        .await;
        r.ev(
            "tool.finished",
            json!({ "id": id, "name": "browser", "outcome": "done", "text": "ok", "duration_ms": 5 }),
        )
        .await;
    }
    r.ev("text.done", json!({ "text": "好了" })).await;
    r.ev(
        "turn.ended",
        json!({ "reason": "done", "assessment": "unverified", "usage": {} }),
    )
    .await;
    assert_eq!(r.learn.look_back(r.s.thread).await.unwrap(), None);
    assert!(r.model.asked.lock().unwrap().is_empty());

    // Once a subsequent turn verifies the task, learning proceeds.
    r.ev("turn.started", json!({})).await;
    r.ev(
        "turn.ended",
        json!({ "reason": "done", "assessment": "verified", "usage": {} }),
    )
    .await;
    let learned = r.learn.look_back(r.s.thread).await.unwrap();
    assert!(learned.is_some());
}

// INV-evo-3
#[tokio::test]
async fn repair_mode_updates_used_bot_skill_after_failure_with_fewer_than_five_steps() {
    let r = rig("repair", Some(DRAFT)).await;
    let old = save::skill_md("shop 註冊", "shop.example：舊做法", "## 步驟\n舊步驟");
    let pid = pending::stage(
        &r.s.db,
        "bot",
        "1",
        None,
        vec![Incoming::new("SKILL.md", old)],
    )
    .await
    .unwrap();
    pending::install(&r.s.db, pid).await.unwrap();

    // Load the existing skill, fail once, then succeed in just 1 acting step (< MIN_STEPS = 5).
    r.ev("chat.user", json!({ "text": "照技能幫我註冊" })).await;
    r.ev("turn.started", json!({})).await;
    r.ev(
        "tool.call",
        json!({ "id": "u0", "name": "use_skill", "args": { "name": "shop 註冊" } }),
    )
    .await;
    r.ev(
        "tool.finished",
        json!({ "id": "u0", "name": "use_skill", "outcome": "done", "text": "ok", "duration_ms": 1 }),
    )
    .await;
    r.ev(
        "tool.call",
        json!({ "id": "u1", "name": "browser", "args": { "url": SHOP } }),
    )
    .await;
    r.ev(
        "tool.finished",
        json!({ "id": "u1", "name": "browser", "outcome": "failed", "text": "button moved", "duration_ms": 5 }),
    )
    .await;
    r.ev(
        "tool.call",
        json!({ "id": "u2", "name": "browser", "args": { "url": SHOP } }),
    )
    .await;
    r.ev(
        "tool.finished",
        json!({ "id": "u2", "name": "browser", "outcome": "done", "text": "ok", "duration_ms": 5 }),
    )
    .await;
    r.ev("text.done", json!({ "text": "好了" })).await;
    r.ev(
        "turn.ended",
        json!({ "reason": "done", "assessment": "verified", "usage": {} }),
    )
    .await;

    let updated = r.learn.look_back(r.s.thread).await.unwrap().unwrap();
    let row = r.s.db.skill_get(updated).await.unwrap().unwrap();
    assert_eq!(row.version, 2);
    let asked = r.model.asked.lock().unwrap()[0].clone();
    assert!(asked.contains(words::LEARN_REPAIR_HINT), "{asked}");
}

// INV-evo-3
#[tokio::test]
async fn settle_last_turn_records_deterministic_skill_outcome() {
    let r = rig("settle", None).await;
    let md = save::skill_md("shop 註冊", "shop.example：註冊", "## 步驟\n1. 開網頁");
    let pid = pending::stage(
        &r.s.db,
        "bot",
        "1",
        None,
        vec![Incoming::new("SKILL.md", md)],
    )
    .await
    .unwrap();
    let installed = pending::install(&r.s.db, pid).await.unwrap().unwrap();
    r.s.db
        .skill_used_in_turn(installed.skill_id, r.s.bot, r.s.thread, Some(42), Some(1))
        .await
        .unwrap();

    let mut end = NewEvent::new(
        "turn.ended",
        "bot",
        json!({ "reason": "done", "assessment": "partial", "usage": {} }).to_string(),
    );
    end.bot_id = Some(r.s.bot);
    end.thread_id = Some(r.s.thread);
    end.turn_id = Some(42);
    r.s.db.append(end).await.unwrap();

    assert_eq!(r.learn.settle_last_turn(r.s.thread).await.unwrap(), 1);
    let log = r.s.db.skill_use_log(installed.skill_id, 5).await.unwrap();
    assert_eq!(log[0].outcome.as_deref(), Some("partial"));
    let st = r.s.db.skill_stats(installed.skill_id).await.unwrap();
    assert_eq!((st.failed, st.fail_streak), (1, 1));
}
