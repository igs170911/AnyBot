//! Tests of automatic titles, renaming and forking.

use anybot_provider::ErrorKind;
use anybot_store::Target;

use crate::SendMode;
use crate::test_support::{Setup, Step, setup, wait_for};

async fn say(s: &Setup, thread: i64, id: &str, text: &str) {
    s.agent
        .send(thread, id.into(), text.into(), SendMode::Queue)
        .await
        .unwrap();
}

async fn wait_title(s: &Setup, thread: i64) -> String {
    wait_for(&s.db, thread, "thread.titled", 1).await;
    s.agent.thread(thread).await.unwrap().title().to_owned()
}

// FR-thr-10
#[tokio::test]
async fn auto_title_after_first_turn() {
    let s = setup("title-auto", 1).await;
    s.fake.script(1, vec![Step::Text("拉麵的做法"), Step::Done]);
    s.fake
        .title_script(vec![Step::Text("「煮拉麵」。\n多餘的說明"), Step::Done]);
    say(&s, s.thread, "a", "怎麼煮拉麵？").await;
    // no summary model: the Bot's own main model makes the title
    assert_eq!(wait_title(&s, s.thread).await, "煮拉麵");
    let calls = s.fake.title_calls();
    assert_eq!(calls.len(), 1);
    let own = s.db.get_bot_models(s.bot).await.unwrap();
    assert_eq!(calls[0].1.model, own[0].model);
    assert_eq!(calls[0].0, own[0].provider_id);
    // the summary model setting is used when set
    let t2 = crate::test_support::new_thread(&s).await;
    s.db.set_setting(
        "bot.summary_model",
        Target::Bot(s.bot),
        "小模型".into(),
        "t",
    )
    .await
    .unwrap();
    say(&s, t2, "c", "你好").await;
    wait_for(&s.db, t2, "thread.titled", 1).await;
    assert_eq!(s.fake.title_calls()[1].1.model, "小模型");
    assert_eq!(s.agent.thread(t2).await.unwrap().title(), "煮拉麵");
    // a second turn does not ask again
    say(&s, t2, "d", "再說一次").await;
    wait_for(&s.db, t2, "turn.ended", 2).await;
    assert_eq!(s.fake.title_calls().len(), 2);
}

#[tokio::test]
async fn title_falls_back_to_first_words() {
    let s = setup("title-fallback", 1).await;
    s.fake.title_script(vec![Step::Fail(ErrorKind::Temporary)]);
    s.db.set_setting(
        "bot.summary_model",
        Target::Bot(s.bot),
        "小模型".into(),
        "t",
    )
    .await
    .unwrap();
    let long = "這是一句很長很長的第一句話用來測試標題是不是只取前二十四個字而已吧";
    say(&s, s.thread, "a", long).await;
    let title = wait_title(&s, s.thread).await;
    assert_eq!(title, long.chars().take(24).collect::<String>());
}

// FR-thr-10
#[tokio::test]
async fn no_summary_model_and_model_fails_uses_first_words() {
    let s = setup("title-nosummary-fail", 1).await;
    s.fake.title_script(vec![Step::Fail(ErrorKind::Temporary)]);
    let long = "這是一句很長很長的第一句話用來測試標題是不是只取前二十四個字而已吧";
    say(&s, s.thread, "a", long).await;
    let title = wait_title(&s, s.thread).await;
    assert_eq!(title, long.chars().take(24).collect::<String>());
    assert_eq!(s.fake.title_calls().len(), 1);
}

// FR-thr-11
#[tokio::test]
async fn custom_title_wins_and_clearing_falls_back() {
    let s = setup("title-custom", 1).await;
    say(&s, s.thread, "a", "你好").await;
    assert_eq!(wait_title(&s, s.thread).await, "標題");
    let t = s.agent.rename_thread(s.thread, "我的").await.unwrap();
    assert_eq!(t.title(), "我的");
    assert!(
        s.agent
            .rename_thread(s.thread, &"長".repeat(41))
            .await
            .is_err()
    );
    let t = s.agent.rename_thread(s.thread, "").await.unwrap();
    assert_eq!(t.title(), "標題");
}

// FR-thr-12
#[tokio::test]
async fn fork_copies_history_until_seq() {
    let s = setup("fork", 1).await;
    s.fake.script(1, vec![Step::Text("答一"), Step::Done]);
    say(&s, s.thread, "a", "問一").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    s.fake.script(1, vec![Step::Text("答二"), Step::Done]);
    say(&s, s.thread, "b", "問二").await;
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let before = s.db.thread_history(s.thread).await.unwrap().len();
    // fork at the first answer
    let first_done =
        s.db.thread_history(s.thread)
            .await
            .unwrap()
            .into_iter()
            .find(|e| e.data.kind == "text.done")
            .unwrap()
            .seq;
    let fork = s.agent.fork_thread(s.thread, first_done).await.unwrap();
    assert_ne!(fork.id, s.thread);
    assert_eq!(fork.forked_from.unwrap().seq, first_done);
    // the source is untouched
    assert_eq!(s.db.thread_history(s.thread).await.unwrap().len(), before);
    // the fork shows the copied part as history
    let page = s.agent.messages(fork.id, None, 50).await.unwrap();
    assert!(page.items.is_empty());
    assert_eq!(page.inherited.len(), 2, "問一 and 答一, not 問二");
    assert_eq!(page.forked_from.unwrap().thread_id, s.thread);
    // and the model sees it: 問一, 答一, then the new question
    s.fake.script(1, vec![Step::Text("答三"), Step::Done]);
    say(&s, fork.id, "c", "新問題").await;
    wait_for(&s.db, fork.id, "turn.ended", 1).await;
    let (_, req) = s.fake.calls().pop().unwrap();
    let seen = format!("{:?}", req.messages);
    assert!(seen.contains("問一") && seen.contains("答一") && seen.contains("新問題"));
    assert!(!seen.contains("問二") && !seen.contains("答二"));
    // unknown message: not found
    assert!(s.agent.fork_thread(s.thread, 999_999).await.is_err());
}

#[tokio::test]
async fn archive_refused_while_running_and_delete_stops() {
    let s = setup("archive-busy", 1).await;
    s.fake.script(1, vec![Step::Text("慢"), Step::Hang]);
    say(&s, s.thread, "a", "嗨").await;
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    assert!(matches!(
        s.agent.set_archived(s.thread, true).await,
        Err(crate::Error::Busy)
    ));
    s.agent.delete_thread(s.thread).await.unwrap();
    assert!(matches!(
        s.agent.thread(s.thread).await,
        Err(crate::Error::NotFound)
    ));
}
