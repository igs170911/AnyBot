//! Tests of the background tidying and the journal: a fake model answers, nothing real is asked.

use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_store::{FileSource, NewEvent, Target, Vault};
use anybot_tools::test_support::{AcceptAll, Setup, setup};
use anybot_tools::{BoxFuture, Curator, ModelAsk};
use serde_json::json;

use super::*;
use crate::Memory;

mod evidence;
mod rule;
mod worth;

/// A model that answers from a list, remembers what it was asked, and can be slow.
#[derive(Default)]
struct FakeModel {
    answers: Mutex<Vec<Option<String>>>,
    asked: Mutex<Vec<(String, String)>>,
    delay: Mutex<Duration>,
    calls: AtomicUsize,
}

impl FakeModel {
    fn says(&self, a: &[&str]) {
        *self.answers.lock().unwrap() = a.iter().rev().map(|s| Some((*s).to_owned())).collect();
    }
    fn fails(&self) {
        *self.answers.lock().unwrap() = vec![None];
    }
    fn count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl ModelAsk for FakeModel {
    fn ask(&self, _bot: i64, system: &str, user: &str) -> BoxFuture<'_, Result<String, String>> {
        self.asked
            .lock()
            .unwrap()
            .push((system.to_owned(), user.to_owned()));
        self.calls.fetch_add(1, Ordering::SeqCst);
        let delay = *self.delay.lock().unwrap();
        let answer = self.answers.lock().unwrap().pop().flatten();
        Box::pin(async move {
            tokio::time::sleep(delay).await;
            answer.ok_or_else(|| "no model".to_owned())
        })
    }
}

struct Rig {
    s: Setup,
    model: Arc<FakeModel>,
    cur: Curation,
}

async fn rig(name: &str) -> Rig {
    let s = setup(&format!("curate-{name}"), 1).await;
    let data = s.db.path().parent().unwrap().to_path_buf();
    let mem = Memory::new(Vault::new(Arc::new(FileSource::new(&data))))
        .with_permit_check(Arc::new(AcceptAll));
    let model = Arc::new(FakeModel::default());
    // the tests do not depend on the time zone of the machine they run on
    // (days counted in UTC unless a test picks a zone)
    s.db.set_setting(
        anybot_tools::TIMEZONE,
        anybot_store::Target::System,
        serde_json::json!("UTC"),
        "t",
    )
    .await
    .unwrap();
    let cur = Curation::new(s.db.clone(), mem, model.clone());
    Rig { s, model, cur }
}

impl Rig {
    async fn say(&self, kind: &str, text: &str) -> u64 {
        let body = match kind {
            "text.done" => json!({ "text": text, "interrupted": false }),
            _ => json!({ "text": text }),
        };
        let mut e = NewEvent::new(kind, "user", body.to_string());
        e.bot_id = Some(self.s.bot);
        e.thread_id = Some(self.s.thread);
        self.s.db.append(e).await.unwrap()
    }

    async fn chat(&self, question: &str, answer: &str) {
        self.say("chat.user", question).await;
        self.say("text.done", answer).await;
    }

    async fn note(&self, title: &str) -> Option<anybot_store::MemNote> {
        self.s
            .db
            .memory_find(title, Some(self.s.bot))
            .await
            .unwrap()
    }

    /// Wait for the note the background work writes.
    async fn noted(&self, title: &str) {
        until(title, || async { self.note(title).await.is_some() }).await;
    }
}

/// Wait (up to 20 seconds) for what happens in the background.
async fn until<F: Future<Output = bool>>(what: &str, done: impl Fn() -> F) {
    for _ in 0..2000 {
        if done().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out waiting: {what}");
}

const ADD: &str =
    r#"好的：[{"op":"add","title":"王小明","content":"電話 0988-111-222","kind":"person"}]"#;

// FR-mem-26
#[tokio::test]
async fn a_new_fact_becomes_a_note_the_chat_tells_about() {
    let r = rig("add").await;
    r.chat("王小明的電話是 0988-111-222", "記下了").await;
    r.model.says(&[ADD]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 1);
    let n = r.note("王小明").await.unwrap();
    assert_eq!(n.kind, "person");
    assert!(n.body.contains("0988-111-222"));
    let v = r.s.db.memory_versions(n.id).await.unwrap();
    assert_eq!(v[0].author, "curate");
    assert!(v[0].message_seq.is_some());
    let noted = r.s.bodies("memory.noted").await;
    assert_eq!(noted.len(), 1);
    let item = &noted[0]["items"][0];
    assert_eq!(item["action"], "add");
    assert_eq!(item["before"], serde_json::Value::Null);
    assert_eq!(item["version"], v[0].id);
    // the model was shown the talk
    let asked = r.model.asked.lock().unwrap();
    assert!(asked[0].1.contains("使用者：王小明的電話"));
}

// FR-mem-26
#[tokio::test]
async fn only_what_is_new_is_read_and_nothing_new_asks_nothing() {
    let r = rig("cursor").await;
    r.chat("王小明的電話是 0988-111-222", "好").await;
    r.model.says(&["[]"]);
    r.cur.curate_thread(r.s.thread).await.unwrap();
    assert_eq!(r.model.count(), 1);
    r.cur.curate_thread(r.s.thread).await.unwrap();
    assert_eq!(r.model.count(), 1);
    r.chat("我喜歡烏龍茶", "好").await;
    r.model.says(&["[]"]);
    r.cur.curate_thread(r.s.thread).await.unwrap();
    let asked = r.model.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    assert!(asked[1].1.contains("烏龍茶") && !asked[1].1.contains("0988"));
}

// FR-mem-26
#[tokio::test]
async fn a_changed_fact_rewrites_its_chunk_and_the_old_version_is_kept_to_go_back_to() {
    let r = rig("update").await;
    r.chat("王小明的電話是 0988-111-222", "好").await;
    r.model.says(&[ADD]);
    r.cur.curate_thread(r.s.thread).await.unwrap();
    let n = r.note("王小明").await.unwrap();
    let chunk = r.s.db.memory_chunks(n.id).await.unwrap()[0].id;
    r.chat("王小明的電話改成 0912-333-444", "好").await;
    let up = format!(r#"[{{"op":"update","chunk":{chunk},"text":"電話 0912-333-444"}}]"#);
    r.model.says(&[&up]);
    r.cur.curate_thread(r.s.thread).await.unwrap();
    let n = r.note("王小明").await.unwrap();
    assert!(n.body.contains("0912") && !n.body.contains("0988"));
    let noted = r.s.bodies("memory.noted").await;
    let item = &noted[1]["items"][0];
    assert_eq!(item["action"], "update");
    let v = r.s.db.memory_versions(n.id).await.unwrap();
    assert_eq!(item["before"], v[1].id);
    assert_eq!(item["version"], v[0].id);
    // what the chat shows is told as the note's new text
    assert!(item["text"].as_str().unwrap().contains("0912"));
}

// FR-mem-26
#[tokio::test]
async fn a_chunk_that_is_no_longer_true_is_marked_and_one_that_is_not_there_is_left_alone() {
    let r = rig("stale").await;
    r.chat("王小明在台北", "好").await;
    r.model.says(&[ADD]);
    r.cur.curate_thread(r.s.thread).await.unwrap();
    let n = r.note("王小明").await.unwrap();
    let chunk = r.s.db.memory_chunks(n.id).await.unwrap()[0].id;
    r.chat("他搬家了", "好").await;
    let both = format!(r#"[{{"op":"stale","chunk":{chunk}}},{{"op":"stale","chunk":99999}}]"#);
    r.model.says(&[&both]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 1);
    let chunks = r.s.db.memory_chunks(n.id).await.unwrap();
    assert!(chunks[0].stale);
}

// FR-mem-28
#[tokio::test]
async fn turning_the_setting_off_means_no_tidying() {
    let r = rig("off").await;
    r.chat("王小明的電話是 0988-111-222", "好").await;
    r.s.db
        .set_setting(SETTING, Target::Bot(r.s.bot), json!(false), "user")
        .await
        .unwrap();
    r.model.says(&[ADD]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 0);
    assert_eq!(r.model.count(), 0);
    assert!(r.note("王小明").await.is_none());
    // and it is on again when turned back on, taking in what was said meanwhile
    r.s.db
        .set_setting(SETTING, Target::Bot(r.s.bot), json!(true), "user")
        .await
        .unwrap();
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 1);
}

// FR-mem-26
#[tokio::test]
async fn without_a_model_nothing_is_done_and_nothing_is_marked_read() {
    let r = rig("nomodel").await;
    r.chat("王小明的電話是 0988-111-222", "好").await;
    r.model.fails();
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 0);
    assert!(r.note("王小明").await.is_none());
    r.model.says(&[ADD]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 1);
}

// FR-mem-25
#[tokio::test]
async fn a_secret_value_is_not_written() {
    let r = rig("secret").await;
    let data = r.s.db.path().parent().unwrap().to_path_buf();
    let vault = Vault::new(Arc::new(FileSource::new(&data)));
    vault
        .add_secret(
            &r.s.db,
            anybot_store::NewSecret {
                kind: anybot_store::Kind::CommandKey,
                name: "key".into(),
                env_name: Some("KEY".into()),
                hint: String::new(),
                bots: vec![r.s.bot],
                value: "sk-very-secret-123".into(),
            },
        )
        .await
        .unwrap();
    r.chat("金鑰是 sk-very-secret-123", "好").await;
    let leak = r#"[{"op":"add","title":"金鑰","content":"sk-very-secret-123"}]"#;
    r.model.says(&[leak]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 0);
    assert!(r.note("金鑰").await.is_none());
}

// FR-mem-26
#[tokio::test]
async fn a_quiet_conversation_is_tidied_once_after_the_idle_time() {
    let r = rig("idle").await;
    let cur = r.cur.clone().with_idle(Duration::from_secs(150));
    r.chat("王小明的電話是 0988-111-222", "好").await;
    r.model.says(&[ADD]);
    // the clock stands still and jumps from one sleep to the next: no real waiting
    tokio::time::pause();
    cur.turn_ended(r.s.bot, r.s.thread);
    tokio::time::sleep(Duration::from_secs(60)).await;
    // another turn before the time is up starts the waiting again
    cur.turn_ended(r.s.bot, r.s.thread);
    tokio::time::sleep(Duration::from_secs(149)).await;
    assert_eq!(
        r.model.count(),
        0,
        "the first turn's time was up, but it is not quiet yet"
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    tokio::time::resume();
    r.noted("王小明").await;
    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(3600)).await;
    assert_eq!(r.model.count(), 1, "tidied once");
}

// NFR-mem-4
#[tokio::test]
async fn a_slow_model_does_not_make_the_conversation_wait() {
    let r = rig("slow").await;
    let hour = Duration::from_secs(3600);
    *r.model.delay.lock().unwrap() = hour;
    let cur = r.cur.clone().with_idle(Duration::ZERO);
    r.chat("王小明的電話是 0988-111-222", "好").await;
    r.model.says(&[ADD]);
    cur.turn_ended(r.s.bot, r.s.thread);
    until("the model is asked", || async { r.model.count() == 1 }).await;
    // the model is still thinking: what the turn does next (here: writing events) goes on
    tokio::time::timeout(Duration::from_secs(20), r.chat("再問一件事", "好"))
        .await
        .expect("the conversation waits for the model");
    assert!(r.note("王小明").await.is_none());
    tokio::time::pause();
    tokio::time::sleep(hour).await;
    tokio::time::resume();
    r.noted("王小明").await;
}

// FR-mem-26
#[tokio::test]
async fn before_a_summary_the_conversation_is_taken_in_at_once() {
    let r = rig("summary").await;
    r.chat("王小明的電話是 0988-111-222", "好").await;
    r.model.says(&[ADD]);
    r.cur.before_summary(r.s.thread).await;
    assert!(r.note("王小明").await.is_some());
}

const DAY: i64 = 86_400_000;
const DAY0: i64 = 1_800_000_000_000 / DAY * DAY;

fn at(seq: u64, kind: &str, text: &str, day: i64) -> anybot_store::Event {
    let body = if kind == "text.done" {
        json!({ "text": text, "interrupted": false })
    } else {
        json!({ "text": text })
    };
    anybot_store::Event {
        seq,
        at_ms: DAY0 + day * DAY + 3_600_000,
        data: NewEvent::new(kind, "user", body.to_string()),
    }
}

fn date(day: i64) -> String {
    anybot_core::Zone::UTC.date(DAY0 + day * DAY)
}

// FR-mem-8
#[tokio::test]
async fn a_journal_is_written_per_day_from_new_events_only() {
    let r = rig("journal").await;
    let bot = r.s.bot;
    let events = vec![
        at(1, "chat.user", "今天討論了報價", 0),
        at(2, "text.done", "好，報價寄出", 0),
        at(3, "chat.user", "隔天決定換供應商", 1),
    ];
    r.model
        .says(&["- 討論報價\n- 連到 [[王小明]]", "- 決定換供應商"]);
    assert_eq!(r.cur.journal_events(bot, 0, &events).await.unwrap(), 2);
    let a = r.note(&words::journal_title(&date(0))).await.unwrap();
    assert_eq!(a.kind, "journal");
    assert!(a.body.contains("[[王小明]]"));
    assert!(r.note(&words::journal_title(&date(1))).await.is_some());
    assert_eq!(
        r.s.db
            .memory_cursor(&format!("journal:{bot}"))
            .await
            .unwrap(),
        3
    );
    // later events of the same day go in the same note
    r.model.says(&["- 談出貨"]);
    let more = vec![at(4, "chat.user", "晚上又談了出貨", 1)];
    assert_eq!(r.cur.journal_events(bot, 3, &more).await.unwrap(), 1);
    let b = r.note(&words::journal_title(&date(1))).await.unwrap();
    assert!(b.body.contains("決定換供應商") && b.body.contains("談出貨"));
}

// FR-mem-8
#[tokio::test]
async fn the_nightly_run_reads_only_what_came_after_the_last_one() {
    let r = rig("journal-db").await;
    r.chat("今天談了報價", "好").await;
    let upto = r.s.db.tail_seq().await.unwrap();
    r.model.says(&["- 報價"]);
    assert_eq!(r.cur.journal(upto).await.unwrap(), 1);
    assert_eq!(r.cur.journal(upto).await.unwrap(), 0);
    assert_eq!(r.model.count(), 1);
}

// FR-mem-8
#[tokio::test]
async fn a_day_without_events_has_no_journal_and_no_model_means_it_waits() {
    let r = rig("journal-none").await;
    let upto = r.s.db.tail_seq().await.unwrap();
    assert_eq!(r.cur.journal(upto).await.unwrap(), 0);
    assert_eq!(r.model.count(), 0);
    r.say("chat.user", "說了一句").await;
    let upto = r.s.db.tail_seq().await.unwrap();
    r.model.fails();
    assert_eq!(r.cur.journal(upto).await.unwrap(), 0);
    r.model.says(&["- 說了一句"]);
    assert_eq!(r.cur.journal(upto).await.unwrap(), 1);
}

// FR-mem-8, FR-set-14
#[tokio::test]
async fn days_are_counted_on_the_clock_of_the_zone_in_use() {
    let r = rig("journal-zone").await;
    // Taiwan: UTC+8
    r.s.db
        .set_setting(
            anybot_tools::TIMEZONE,
            anybot_store::Target::System,
            serde_json::json!("Asia/Taipei"),
            "t",
        )
        .await
        .unwrap();
    let cur = r.cur.clone();
    let bot = r.s.bot;
    // 23:00 and 17:00 UTC of one UTC day are 07:00 and 01:00 the next day here: one local day
    // each side of 16:00 UTC, two days
    let events = vec![
        {
            let mut e = at(1, "chat.user", "晚上十一點前說的", 0);
            e.at_ms = DAY0 + 15 * 3_600_000;
            e
        },
        {
            let mut e = at(2, "chat.user", "過了本地午夜說的", 0);
            e.at_ms = DAY0 + 17 * 3_600_000;
            e
        },
    ];
    r.model.says(&["- 前一天", "- 後一天"]);
    assert_eq!(cur.journal_events(bot, 0, &events).await.unwrap(), 2);
    assert!(r.note(&words::journal_title(&date(0))).await.is_some());
    assert!(r.note(&words::journal_title(&date(1))).await.is_some());
    // 15:00 UTC is 23:00 here
    let zone = anybot_tools::zone(&r.s.db).await;
    assert_eq!(zone.hour(DAY0 + 15 * 3_600_000), 23);
    assert_eq!(zone.hour(DAY0 + 17 * 3_600_000), 1);
}

// INV-curate-1
#[tokio::test]
async fn invalid_json_does_not_advance_cursor_and_long_threads_curate_in_batches() {
    let r = rig("checkpoint").await;
    let th = r.s.thread;
    r.say("chat.user", "記住我喜歡深色主題").await;
    let cursor_name = format!("curate:{th}");

    // 1. Invalid JSON must NOT advance cursor.
    r.model.says(&["not valid json at all"]);
    assert_eq!(r.cur.curate_thread(th).await.unwrap(), 0);
    assert_eq!(r.s.db.memory_cursor(&cursor_name).await.unwrap(), 0);

    // 2. Valid empty array [] DOES advance cursor as no-op.
    r.model.says(&["[]"]);
    assert_eq!(r.cur.curate_thread(th).await.unwrap(), 0);
    let after_empty = r.s.db.memory_cursor(&cursor_name).await.unwrap();
    assert!(after_empty > 0);
    assert_eq!(r.cur.curate_thread(th).await.unwrap(), 0);
    assert_eq!(r.model.count(), 2);

    // 3. Long conversation exceeding CONVERSATION_CHARS advances in batches without skipping old events.
    let big = "a".repeat(1400);
    for i in 0..12 {
        r.say("chat.user", &format!("batch-{i}-{big}")).await;
    }
    let all =
        r.s.db
            .thread_range(th, after_empty + 1, u64::MAX)
            .await
            .unwrap();
    let newest_seq = all.last().unwrap().seq;

    r.model.says(&["[]", "[]"]);
    assert_eq!(r.cur.curate_thread(th).await.unwrap(), 0);
    let first_batch_cursor = r.s.db.memory_cursor(&cursor_name).await.unwrap();
    assert!(first_batch_cursor > after_empty);
    assert!(
        first_batch_cursor < newest_seq,
        "first batch must not jump past unread events"
    );

    assert_eq!(r.cur.curate_thread(th).await.unwrap(), 0);
    let second_batch_cursor = r.s.db.memory_cursor(&cursor_name).await.unwrap();
    assert_eq!(second_batch_cursor, newest_seq);
}
