//! Tests of the engine's hands on the real agent and store.

use anybot_flows::{BotAsk, Hands, OutputAsk};
use anybot_store::{FileFilter, NewBot};

use crate::AppState;
use crate::test_support::{temp_db, vault_of};

fn state(name: &str) -> AppState {
    let db = temp_db(name);
    AppState::new(db.clone(), vault_of(&db))
}

fn hands(s: &AppState) -> super::AgentHands {
    let gateway = std::sync::Arc::new(crate::gateway::SavedServices::new(
        s.db().clone(),
        s.vault().clone(),
        anybot_provider::Backoff::default(),
        anybot_provider::AcpPool::default(),
    ));
    super::AgentHands {
        db: s.db().clone(),
        agent: s.agent().clone(),
        ask: std::sync::Arc::new(anybot_agent::GatewayAsk::new(s.db().clone(), gateway)),
        pages: s.watched_pages(),
    }
}

async fn new_bot(s: &AppState, name: &str) -> i64 {
    let b = NewBot {
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(name),
        pinned: false,
        sort: None,
        group_id: None,
    };
    s.db().create_bot(b).await.unwrap().id
}

fn out(bot: Option<i64>, save_as: Option<i64>) -> OutputAsk {
    OutputAsk {
        flow: "晨報".into(),
        flow_id: 5,
        bot,
        notify: false,
        save_as,
        text: "好了".into(),
        result: "三則新聞".into(),
        files: Vec::new(),
    }
}

// FR-wf-9
#[tokio::test]
async fn an_output_goes_into_the_bots_chat_and_onto_the_files_page() {
    let s = state("flow_hands_output");
    let b = new_bot(&s, "小幫手").await;
    let h = hands(&s);
    h.output(out(Some(b), Some(b))).await.unwrap();
    let thread = s.db().thread_for_bot(b).await.unwrap().unwrap();
    assert_eq!(thread.title(), "〔工作流〕晨報");
    // each run's output gets a conversation of its own (user 12-05)
    let first = thread.id;
    h.output(out(Some(b), None)).await.unwrap();
    let second = s.db().thread_for_bot(b).await.unwrap().unwrap();
    assert_ne!(second.id, first);
    let said = s.db().thread_history(thread.id).await.unwrap();
    assert!(
        said.iter()
            .any(|e| e.data.kind == "chat.notice" && e.data.body.contains("三則新聞"))
    );
    let files = s
        .db()
        .list_files(
            FileFilter {
                bot_id: Some(b),
                ..FileFilter::default()
            },
            10,
        )
        .await
        .unwrap();
    assert_eq!(files[0].name, "晨報.md");
    let bytes = tokio::fs::read(s.db().file_path(&files[0])).await.unwrap();
    assert_eq!(bytes, "三則新聞".as_bytes());
}

// FR-wf-9
#[tokio::test]
async fn telling_the_person_writes_a_notice_for_the_push_watcher() {
    let s = state("flow_hands_notice");
    let h = hands(&s);
    let mut o = out(None, None);
    o.notify = true;
    h.output(o).await.unwrap();
    let all = s.db().read_since(0, 1000).await.unwrap();
    let n = all.iter().find(|e| e.data.kind == "flow.notice").unwrap();
    let b: serde_json::Value = serde_json::from_str(&n.data.body).unwrap();
    assert_eq!(
        (b["flow_id"].as_i64(), b["text"].as_str()),
        (Some(5), Some("好了"))
    );
}

// FR-wf-5
#[tokio::test]
async fn a_bot_that_is_gone_fails_the_card_and_files_go_along_as_attachments() {
    let s = state("flow_hands_bot");
    let h = hands(&s);
    let ask = |bot, files: Vec<String>| BotAsk {
        bot,
        flow: "晨報".into(),
        step: 2,
        text: "整理".into(),
        files,
        key: format!("k-{bot}"),
        scheduled: false,
        repair: false,
    };
    let gone = h.start_bot(ask(99, vec![])).await.unwrap_err();
    assert!(gone.0.contains("flow_bot_gone"));
    let b = new_bot(&s, "寫作夥伴").await;
    h.output(out(None, Some(b))).await.unwrap();
    let file = s.db().list_files(FileFilter::default(), 1).await.unwrap()[0]
        .id
        .clone();
    let thread = h.start_bot(ask(b, vec![file])).await.unwrap();
    let t = s.db().get_thread(thread).await.unwrap().unwrap();
    assert_eq!(t.title_custom.as_deref(), Some("〔工作流〕晨報 第 2 步"));
    let first = s
        .db()
        .thread_history(thread)
        .await
        .unwrap()
        .into_iter()
        .find(|e| e.data.kind == "chat.user")
        .unwrap();
    assert!(
        first.data.body.contains("晨報.md") && first.data.body.contains("整理"),
        "{}",
        first.data.body
    );
    let end = h.bot_answer(thread).await.unwrap_err();
    assert!(end.0.contains("flow_bot_failed"), "no model: {}", end.0);
}

// FR-sch-5
#[tokio::test]
async fn a_schedule_conversation_is_titled_with_the_date() {
    let s = state("flow_hands_schedule");
    let h = hands(&s);
    let b = new_bot(&s, "研究助理").await;
    let ask = BotAsk {
        bot: b,
        flow: "晨報".into(),
        step: 2,
        text: "整理".into(),
        files: vec![],
        key: "k-s".into(),
        scheduled: true,
        repair: false,
    };
    let thread = h.start_bot(ask).await.unwrap();
    let t = s.db().get_thread(thread).await.unwrap().unwrap();
    let title = t.title_custom.unwrap_or_default();
    assert!(
        title.starts_with("〔排程〕晨報 ") && title.ends_with("第 2 步"),
        "{title}"
    );
    // FR-set-14: today in the zone in use
    assert!(title.contains(&super::today(s.db()).await));
    s.db()
        .set_setting(
            anybot_tools::TIMEZONE,
            anybot_store::Target::System,
            serde_json::json!("Pacific/Kiritimati"),
            "t",
        )
        .await
        .unwrap();
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let kiri = anybot_core::Zone::named("Pacific/Kiritimati").unwrap();
    let want = kiri.format(i64::try_from(ms).unwrap(), "%-m/%-d");
    assert_eq!(super::today(s.db()).await, want);
}

mod hand_screen {
    use std::sync::Arc;

    use anybot_machine::{LiveScreen, Rechecker};
    use anybot_screen::Act;
    use anybot_screen::test_support::FakeScreen;
    use serde_json::json;

    use crate::screen_here::{HandRecheck, HandScreen};
    use crate::video::Encoders;

    // What the person does in the host's live view is done on the hand's own screen
    #[tokio::test]
    async fn the_persons_input_is_done_on_the_screen_and_a_non_input_is_refused() {
        let fake = Arc::new(FakeScreen::demo());
        let screen = HandScreen {
            screen: fake.clone(),
            encoders: Arc::new(Encoders::new(std::path::Path::new("."))),
            person: anybot_screen::Person::default(),
        };
        screen
            .input(json!({"type": "move", "x": 0.5, "y": 0.5, "w": 100, "h": 100}))
            .await
            .unwrap();
        assert!(
            fake.acts().iter().any(|a| matches!(a, Act::Move { .. })),
            "{:?}",
            fake.acts()
        );
        let err = screen.input(json!({"type": "dance"})).await.unwrap_err();
        assert_eq!(err, "not an input");
    }

    // FR-scr-24: asking the hand to try again reports the state of its screen tool
    #[tokio::test]
    async fn a_retry_reports_the_state_of_the_screen_tool() {
        let fake = Arc::new(FakeScreen::demo());
        let caps = HandRecheck {
            engine_ready: true,
            screen: fake,
        }
        .recheck()
        .await;
        assert!(caps.screen);
    }
}

// A page that could not be read is told with its reason, never as an empty page
#[tokio::test]
async fn a_watched_page_that_cannot_be_read_says_why() {
    use anybot_browser::Unread;
    let s = state("flow_hands_page");
    let e = hands(&s).read_page("http://127.0.0.1:1/".into()).await;
    assert!(format!("{e:?}").contains("flow_page_"), "{e:?}");
    for (why, code, param) in [
        (Unread::Status(500), "flow_page_status", "500"),
        (
            Unread::Moved("https://example.com/b".into()),
            "flow_page_moved",
            "example.com/b",
        ),
        (Unread::Empty, "flow_page_empty", "{}"),
        (Unread::Unreachable, "flow_page_unreachable", "{}"),
    ] {
        let (got, params) = super::unread(&why);
        assert_eq!(got, code);
        assert!(params.to_string().contains(param), "{params}");
    }
}
