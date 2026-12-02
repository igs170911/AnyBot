//! Tests of managing threads: listing, renaming, archiving, deleting, forking, read marks, reactions, search.

use serde_json::{Value, json};

use crate::error::Error;
use crate::projection::{Item, Status};
use crate::test_support::{Setup, Step, new_thread, setup, wait_for, wait_idle};
use crate::{SendMode, ThreadState};

/// Say `text` in `thread` and wait until the turn is over.
async fn talk(s: &Setup, thread: i64, cid: &str, text: &str) {
    let before = turns_ended(s, thread).await;
    s.agent
        .send(thread, cid.into(), text.into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, thread, "turn.ended", before + 1).await;
    for _ in 0..400 {
        if !s.agent.is_running(thread) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    unreachable!("the thread stays busy");
}

async fn turns_ended(s: &Setup, thread: i64) -> usize {
    let events = s.db.thread_history(thread).await.unwrap();
    events
        .iter()
        .filter(|e| e.data.kind == "turn.ended")
        .count()
}

fn is_invalid(e: &Error, code: &str) -> bool {
    matches!(e, Error::Invalid { code: c, .. } if *c == code)
}

#[tokio::test]
async fn a_new_thread_belongs_to_the_bot_and_an_unknown_bot_has_none() {
    let s = setup("mg-create", 1).await;
    let t = s.agent.create_thread(s.bot).await.unwrap();
    assert_eq!(t.bot_id, s.bot);
    assert_ne!(t.id, s.thread);
    assert!(matches!(
        s.agent.create_thread(s.bot + 500).await,
        Err(Error::NotFound)
    ));
}

#[tokio::test]
async fn threads_are_listed_newest_first_in_pages_with_their_state() {
    let s = setup("mg-list", 1).await;
    let second = new_thread(&s).await;
    let third = new_thread(&s).await;
    let all = s
        .agent
        .list_threads(s.bot, false, None, 10, "dev")
        .await
        .unwrap();
    let ids: Vec<i64> = all.iter().map(|r| r.thread.id).collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains(&s.thread) && ids.contains(&second) && ids.contains(&third));
    assert!(
        all.iter()
            .all(|r| r.state == ThreadState::Idle && !r.unread)
    );
    let page = s
        .agent
        .list_threads(s.bot, false, None, 2, "dev")
        .await
        .unwrap();
    assert_eq!(page.len(), 2);
    let last = &page[1].thread;
    let rest = s
        .agent
        .list_threads(s.bot, false, Some((last.updated_ms, last.id)), 2, "dev")
        .await
        .unwrap();
    assert_eq!(rest.len(), 1);
    assert!(!page.iter().any(|r| r.thread.id == rest[0].thread.id));
}

#[tokio::test]
async fn a_running_thread_is_listed_as_running() {
    let s = setup("mg-running", 1).await;
    s.fake.script(1, vec![Step::Text("…"), Step::Hang]);
    s.agent
        .send(s.thread, "c1".into(), "hi".into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    let rows = s
        .agent
        .list_threads(s.bot, false, None, 10, "dev")
        .await
        .unwrap();
    let mine = rows.iter().find(|r| r.thread.id == s.thread).unwrap();
    assert_eq!(mine.state, ThreadState::Running);
    s.agent.stop(s.thread);
    wait_idle(&s).await;
}

#[tokio::test]
async fn an_answer_the_device_has_not_seen_marks_the_thread_unread_until_it_reads() {
    let s = setup("mg-unread", 1).await;
    talk(&s, s.thread, "c1", "hi").await;
    let rows = s
        .agent
        .list_threads(s.bot, false, None, 10, "phone")
        .await
        .unwrap();
    assert!(rows[0].unread);
    let last =
        s.db.thread_history(s.thread)
            .await
            .unwrap()
            .last()
            .unwrap()
            .seq;
    s.agent.mark_read("phone", s.thread, last).await.unwrap();
    assert_eq!(s.agent.read_mark("phone", s.thread).await.unwrap(), last);
    let rows = s
        .agent
        .list_threads(s.bot, false, None, 10, "phone")
        .await
        .unwrap();
    assert!(!rows[0].unread);
    assert_eq!(
        s.agent.read_mark("laptop", s.thread).await.unwrap(),
        0,
        "marks are per device"
    );
}

#[tokio::test]
async fn marking_an_unknown_thread_read_is_not_found() {
    let s = setup("mg-mark", 1).await;
    assert!(matches!(
        s.agent.mark_read("d", s.thread + 99, 1).await,
        Err(Error::NotFound)
    ));
}

#[tokio::test]
async fn a_thread_can_be_renamed_and_an_empty_name_goes_back_to_the_automatic_title() {
    let s = setup("mg-rename", 1).await;
    let t = s
        .agent
        .rename_thread(s.thread, "  我的計畫  ")
        .await
        .unwrap();
    assert_eq!(t.title(), "我的計畫");
    let t = s.agent.rename_thread(s.thread, "").await.unwrap();
    assert_eq!(t.title_custom, None);
}

#[tokio::test]
async fn a_bad_name_or_an_unknown_thread_is_refused() {
    let s = setup("mg-badname", 1).await;
    for bad in ["a\nb".to_owned(), "長".repeat(200)] {
        let e = s.agent.rename_thread(s.thread, &bad).await.unwrap_err();
        assert!(is_invalid(&e, "bad_title"), "{e:?}");
    }
    assert!(matches!(
        s.agent.rename_thread(s.thread + 99, "x").await,
        Err(Error::NotFound)
    ));
}

#[tokio::test]
async fn archiving_moves_a_thread_between_the_two_lists_and_back() {
    let s = setup("mg-archive", 1).await;
    let other = new_thread(&s).await;
    let t = s.agent.set_archived(other, true).await.unwrap();
    assert!(t.archived_ms.is_some());
    let live = s
        .agent
        .list_threads(s.bot, false, None, 10, "d")
        .await
        .unwrap();
    assert!(!live.iter().any(|r| r.thread.id == other));
    let gone = s
        .agent
        .list_threads(s.bot, true, None, 10, "d")
        .await
        .unwrap();
    assert_eq!(
        gone.iter().map(|r| r.thread.id).collect::<Vec<_>>(),
        vec![other]
    );
    assert!(
        s.agent
            .set_archived(other, false)
            .await
            .unwrap()
            .archived_ms
            .is_none()
    );
}

#[tokio::test]
async fn a_running_thread_cannot_be_archived_but_can_be_restored() {
    let s = setup("mg-archive-busy", 1).await;
    s.fake.script(1, vec![Step::Text("…"), Step::Hang]);
    s.agent
        .send(s.thread, "c1".into(), "hi".into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    assert!(matches!(
        s.agent.set_archived(s.thread, true).await,
        Err(Error::Busy)
    ));
    assert!(s.agent.set_archived(s.thread, false).await.is_ok());
    s.agent.stop(s.thread);
    wait_idle(&s).await;
    assert!(matches!(
        s.agent.set_archived(s.thread + 99, true).await,
        Err(Error::NotFound)
    ));
}

#[tokio::test]
async fn deleting_stops_a_running_turn_and_the_thread_is_gone() {
    let s = setup("mg-delete", 1).await;
    s.fake.script(1, vec![Step::Text("…"), Step::Hang]);
    s.agent
        .send(s.thread, "c1".into(), "hi".into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    s.agent.delete_thread(s.thread).await.unwrap();
    wait_idle(&s).await;
    assert!(matches!(
        s.agent.thread(s.thread).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        s.agent.delete_thread(s.thread).await,
        Err(Error::NotFound)
    ));
    let rows = s
        .agent
        .list_threads(s.bot, false, None, 10, "d")
        .await
        .unwrap();
    assert!(!rows.iter().any(|r| r.thread.id == s.thread));
}

// FR-thr-12
#[tokio::test]
async fn a_fork_continues_from_the_chosen_message_and_remembers_where_it_came_from() {
    let s = setup("mg-fork", 1).await;
    s.fake.script(1, vec![Step::Text("第一個答案"), Step::Done]);
    talk(&s, s.thread, "c1", "第一個問題").await;
    s.fake.script(1, vec![Step::Text("第二個答案"), Step::Done]);
    talk(&s, s.thread, "c2", "第二個問題").await;
    let events = s.db.thread_history(s.thread).await.unwrap();
    let cut = events
        .iter()
        .find(|e| e.data.kind == "turn.ended")
        .unwrap()
        .seq;
    let fork = s.agent.fork_thread(s.thread, cut).await.unwrap();
    let link = fork.forked_from.unwrap();
    assert_eq!((link.thread_id, link.seq), (s.thread, cut));
    let items = s.agent.messages(fork.id, None, 50).await.unwrap();
    let shown: Vec<String> = items
        .inherited
        .iter()
        .filter_map(|i| match i {
            Item::User { text, .. } | Item::Bot { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        shown,
        ["第一個問題", "第一個答案"],
        "the later talk is not copied"
    );
    assert!(items.items.is_empty(), "nothing of its own yet");
    let info = items.forked_from.unwrap();
    assert_eq!((info.thread_id, info.seq), (s.thread, cut));
}

#[tokio::test]
async fn forking_an_unknown_thread_or_message_is_not_found() {
    let s = setup("mg-fork-bad", 1).await;
    assert!(matches!(
        s.agent.fork_thread(s.thread + 99, 1).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        s.agent.fork_thread(s.thread, 99_999).await,
        Err(Error::NotFound)
    ));
}

#[tokio::test]
async fn the_prompt_history_of_a_fork_is_the_inherited_part_then_its_own() {
    let s = setup("mg-history", 1).await;
    talk(&s, s.thread, "c1", "原來的問題").await;
    let cut =
        s.db.thread_history(s.thread)
            .await
            .unwrap()
            .iter()
            .rfind(|e| e.data.kind == "turn.ended")
            .unwrap()
            .seq;
    let fork = s.agent.fork_thread(s.thread, cut).await.unwrap();
    talk(&s, fork.id, "c2", "分支的問題").await;
    let fork = s.agent.thread(fork.id).await.unwrap();
    let history = s.agent.prompt_history(&fork).await.unwrap();
    let users: Vec<String> = history
        .iter()
        .filter(|e| e.data.kind == "chat.user")
        .map(|e| {
            serde_json::from_str::<Value>(&e.data.body).unwrap()["text"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(users, ["原來的問題", "分支的問題"]);
    let plain = s.agent.thread(s.thread).await.unwrap();
    let own = s.agent.prompt_history(&plain).await.unwrap();
    assert!(own.iter().all(|e| e.data.thread_id == Some(s.thread)));
}

#[tokio::test]
async fn an_inherited_turn_that_looked_running_is_shown_as_done() {
    let s = setup("mg-inherited", 1).await;
    talk(&s, s.thread, "c1", "問").await;
    // a fork made from a point where the answer was still being written
    let events = s.db.thread_history(s.thread).await.unwrap();
    let mid = events
        .iter()
        .find(|e| e.data.kind == "turn.started")
        .unwrap()
        .seq;
    let fork = s.agent.fork_thread(s.thread, mid).await.unwrap();
    let (items, info) = s.agent.inherited(&fork).await.unwrap();
    assert!(info.is_some());
    for i in &items {
        if let Item::Bot { status, .. } = i {
            assert_eq!(*status, Status::Done);
        }
    }
    assert!(
        items.iter().any(|i| matches!(i, Item::Bot { .. })),
        "{items:?}"
    );
}

#[tokio::test]
async fn a_thread_that_is_no_fork_inherits_nothing() {
    let s = setup("mg-noinherit", 1).await;
    let t = s.agent.thread(s.thread).await.unwrap();
    let (items, info) = s.agent.inherited(&t).await.unwrap();
    assert!(items.is_empty() && info.is_none());
}

#[tokio::test]
async fn a_reaction_is_an_event_on_the_answer_it_names() {
    let s = setup("mg-react", 1).await;
    talk(&s, s.thread, "c1", "問").await;
    let started =
        s.db.thread_history(s.thread)
            .await
            .unwrap()
            .iter()
            .find(|e| e.data.kind == "turn.started")
            .unwrap()
            .seq;
    s.agent
        .react(s.thread, started, "  👍 ", true)
        .await
        .unwrap();
    let events = s.db.thread_history(s.thread).await.unwrap();
    let r = events
        .iter()
        .rfind(|e| e.data.kind == "chat.reaction")
        .unwrap();
    let body: Value = serde_json::from_str(&r.data.body).unwrap();
    assert_eq!(
        body,
        json!({"target_seq": started, "emoji": "👍", "on": true})
    );
    s.agent.react(s.thread, started, "👍", false).await.unwrap();
}

#[tokio::test]
async fn an_emoji_must_be_one_short_piece_of_text() {
    let s = setup("mg-react-bad", 1).await;
    talk(&s, s.thread, "c1", "問").await;
    let started =
        s.db.thread_history(s.thread)
            .await
            .unwrap()
            .iter()
            .find(|e| e.data.kind == "turn.started")
            .unwrap()
            .seq;
    for bad in ["", "   ", &"x".repeat(17)] {
        let e = s
            .agent
            .react(s.thread, started, bad, true)
            .await
            .unwrap_err();
        assert!(is_invalid(&e, "bad_emoji"), "{bad:?}: {e:?}");
    }
    s.agent
        .react(s.thread, started, &"x".repeat(16), true)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_reaction_needs_an_answer_to_react_to() {
    let s = setup("mg-react-target", 1).await;
    talk(&s, s.thread, "c1", "問").await;
    let user =
        s.db.thread_history(s.thread)
            .await
            .unwrap()
            .iter()
            .find(|e| e.data.kind == "chat.user")
            .unwrap()
            .seq;
    assert!(matches!(
        s.agent.react(s.thread, user, "👍", true).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        s.agent.react(s.thread + 99, 1, "👍", true).await,
        Err(Error::NotFound)
    ));
}

#[tokio::test]
async fn search_finds_messages_and_thread_names_of_one_bot_or_all() {
    let s = setup("mg-search", 1).await;
    talk(&s, s.thread, "c1", "找一找獨特的蘋果派").await;
    let hits = s.agent.search("蘋果派", Some(s.bot), 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].thread_id, s.thread);
    assert!(hits[0].snippet.contains("蘋果派"));
    assert!(
        s.agent
            .search("蘋果派", Some(s.bot + 1), 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(s.agent.search("蘋果派", None, 10).await.unwrap().len(), 1);
    s.agent.rename_thread(s.thread, "晚餐點子").await.unwrap();
    let names = s.agent.search_names("晚餐", None, 10).await.unwrap();
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].thread_title, "晚餐點子");
    assert!(
        s.agent
            .search_names("沒有這個", None, 10)
            .await
            .unwrap()
            .is_empty()
    );
}
