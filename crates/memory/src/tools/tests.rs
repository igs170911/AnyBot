//! Tests of the four tools: a Bot remembers, finds, rewrites and forgets; secrets are refused; one Bot cannot touch another's notes.

use std::sync::Arc;

use anybot_store::{FileSource, Kind, MemFilter, NewSecret, Vault};
use anybot_tools::test_support::{AcceptAll, Setup, setup};
use anybot_tools::{Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::Memory;

struct Rig {
    s: Setup,
    vault: Vault,
    tools: Vec<Arc<dyn Tool>>,
}

async fn rig(name: &str) -> Rig {
    let s = setup(&format!("memory-{name}"), 0).await;
    let data = s.db.path().parent().unwrap().to_path_buf();
    let vault = Vault::new(Arc::new(FileSource::new(&data)));
    let tools = Memory::new(vault.clone())
        .with_permit_check(Arc::new(AcceptAll))
        .tools();
    Rig { s, vault, tools }
}

impl Rig {
    fn ctx(&self, bot: i64) -> ToolContext {
        let (mut ctx, _tx) = self.s.ctx("c1");
        ctx.bot_id = bot;
        ctx
    }

    async fn as_bot(&self, bot: i64, name: &str, args: Value) -> ToolOutput {
        let tool = self.tools.iter().find(|t| t.name() == name).unwrap();
        tool.run(args, self.ctx(bot)).await
    }

    async fn call(&self, name: &str, args: Value) -> ToolOutput {
        self.as_bot(self.s.bot, name, args).await
    }
}

fn chunk_number(text: &str) -> i64 {
    let at = text.find("段落 ").unwrap() + "段落 ".len();
    text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

#[tokio::test]
async fn a_fact_becomes_a_note_with_a_link_and_the_message_it_came_from() {
    // FR-mem-1, FR-mem-4, FR-mem-6, FR-mem-22
    let r = rig("remember").await;
    let seq = r
        .s
        .db
        .append(anybot_store::NewEvent {
            thread_id: Some(r.s.thread),
            bot_id: Some(r.s.bot),
            ..anybot_store::NewEvent::new("chat.user", "user", json!({ "text": "x" }).to_string())
        })
        .await
        .unwrap();
    let o = r
        .call("remember", json!({ "title": "王小明", "kind": "person", "content": "A 公司負責合約的，電話 0988-111-222，見 [[A 公司]]" }))
        .await;
    assert!(!o.is_error, "{}", o.text);
    let notes = r.s.db.memory_list(MemFilter::default()).await.unwrap();
    assert_eq!(
        (
            notes[0].kind.as_str(),
            notes[0].owner_bot,
            notes[0].by.as_str()
        ),
        ("person", Some(r.s.bot), "bot")
    );
    let links = r.s.db.memory_links(notes[0].id).await.unwrap();
    assert_eq!(links[0].title, "A 公司");
    let chunk = r.s.db.memory_chunks(notes[0].id).await.unwrap()[0].id;
    let src = r.s.db.memory_sources(vec![chunk]).await.unwrap();
    assert_eq!(src[0].message_seq, i64::try_from(seq).unwrap());
    let bad = r
        .call(
            "remember",
            json!({ "title": "x", "content": "y", "kind": "pet" }),
        )
        .await;
    assert!(bad.is_error);
}

#[tokio::test]
async fn recall_lists_chunks_with_numbers_dates_sources_and_stale_marks() {
    // FR-mem-21
    let r = rig("recall").await;
    r.call(
        "remember",
        json!({ "title": "王小明", "content": "負責合約，電話 0988-111-222" }),
    )
    .await;
    let o = r.call("recall", json!({ "query": "联系 合约 电话" })).await;
    assert!(
        !o.is_error && o.text.contains("〔王小明〕") && o.text.contains("段落 "),
        "{}",
        o.text
    );
    assert!(o.text.contains("今天"));
    let n = r
        .call("recall", json!({ "query": "完全不相關的東西" }))
        .await;
    assert_eq!(n.text, crate::words::NOTHING_FOUND);
    let mine_only = r
        .call("recall", json!({ "query": "合約", "scope": "all" }))
        .await;
    assert_eq!(
        mine_only.text,
        crate::words::NOTHING_FOUND,
        "the note is not for all Bots"
    );
}

#[tokio::test]
async fn a_phone_change_keeps_the_old_number_as_before() {
    // FR-mem-23
    let r = rig("update").await;
    r.call(
        "remember",
        json!({ "title": "王小明", "content": "電話 0988-111-222" }),
    )
    .await;
    let found = r.call("recall", json!({ "query": "電話" })).await;
    let id = chunk_number(&found.text);
    let o = r
        .call(
            "update_note",
            json!({ "chunk_id": id, "text": "電話 0912-333-444", "stale": true }),
        )
        .await;
    assert!(!o.is_error, "{}", o.text);
    let found = r.call("recall", json!({ "query": "電話" })).await;
    assert!(found.text.contains("（以前）電話 0988"), "{}", found.text);
    assert!(found.text.contains("0912-333-444"));
    let note =
        r.s.db
            .memory_list(MemFilter::default())
            .await
            .unwrap()
            .remove(0);
    assert_eq!(r.s.db.memory_versions(note.id).await.unwrap().len(), 2);
    let none = r.call("update_note", json!({ "chunk_id": id })).await;
    assert!(none.is_error);
}

#[tokio::test]
async fn much_the_same_text_is_reported_and_the_bot_chooses_replace_or_add() {
    // FR-mem-22
    let r = rig("similar").await;
    r.call(
        "remember",
        json!({ "title": "茶", "content": "他每天早上喝一杯烏龍茶不加糖" }),
    )
    .await;
    let o = r
        .call(
            "remember",
            json!({ "title": "茶", "content": "他每天早上喝一杯烏龍茶不加糖。" }),
        )
        .await;
    assert!(o.text.contains("mode"), "{}", o.text);
    let note =
        r.s.db
            .memory_list(MemFilter::default())
            .await
            .unwrap()
            .remove(0);
    assert_eq!(
        r.s.db.memory_versions(note.id).await.unwrap().len(),
        1,
        "nothing saved yet"
    );
    let o = r.call("remember", json!({ "title": "茶", "content": "他每天早上喝一杯烏龍茶不加糖。", "mode": "replace" })).await;
    assert!(!o.is_error);
    assert_eq!(r.s.db.memory_chunks(note.id).await.unwrap().len(), 1);
    r.call(
        "remember",
        json!({ "title": "茶", "content": "他每天早上喝一杯烏龍茶不加糖。", "mode": "add" }),
    )
    .await;
    assert_eq!(r.s.db.memory_versions(note.id).await.unwrap().len(), 3);
}

#[tokio::test]
async fn a_secret_is_refused_and_never_stored() {
    // FR-mem-25, NFR-mem-10
    let r = rig("secret").await;
    r.vault
        .add_secret(
            &r.s.db,
            NewSecret {
                kind: Kind::CommandKey,
                name: "github".into(),
                env_name: Some("GITHUB_TOKEN".into()),
                hint: String::new(),
                bots: vec![r.s.bot],
                value: "ghp_canary_value_12345".into(),
            },
        )
        .await
        .unwrap();
    let o = r
        .call(
            "remember",
            json!({ "title": "token", "content": "GitHub 的金鑰是 ghp_canary_value_12345" }),
        )
        .await;
    assert!(o.is_error && o.text.contains("秘密"), "{}", o.text);
    assert!(
        r.s.db
            .memory_list(MemFilter::default())
            .await
            .unwrap()
            .is_empty()
    );
    r.call(
        "remember",
        json!({ "title": "gh", "content": "token 是 github 那個" }),
    )
    .await;
    let id = chunk_number(
        &r.call("recall", json!({ "query": "token github" }))
            .await
            .text,
    );
    let o = r
        .call(
            "update_note",
            json!({ "chunk_id": id, "text": "ghp_canary_value_12345" }),
        )
        .await;
    assert!(o.is_error);
}

#[tokio::test]
async fn forgetting_goes_to_recently_deleted_and_only_by_number_and_only_its_own() {
    // FR-mem-24
    let r = rig("forget").await;
    r.call(
        "remember",
        json!({ "title": "甲", "content": "第一段\n\n## 乙\n第二段" }),
    )
    .await;
    let note =
        r.s.db
            .memory_list(MemFilter::default())
            .await
            .unwrap()
            .remove(0);
    let o = r.call("forget", json!({})).await;
    assert!(o.is_error, "a number is needed");
    let chunks = r.s.db.memory_chunks(note.id).await.unwrap();
    let o = r.call("forget", json!({ "chunk_id": chunks[1].id })).await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(r.s.db.memory_chunks(note.id).await.unwrap().len(), 1);
    let other = r
        .as_bot(r.s.bot + 100, "forget", json!({ "note_id": note.id }))
        .await;
    assert!(other.is_error, "another Bot's note");
    let o = r.call("forget", json!({ "note_id": note.id })).await;
    assert!(!o.is_error && o.text.contains("30"));
    let gone =
        r.s.db
            .memory_list(MemFilter {
                deleted: true,
                ..Default::default()
            })
            .await
            .unwrap();
    assert_eq!(gone.len(), 1);
    assert!(r.s.db.memory_restore(note.id).await.unwrap());
    assert!(
        r.call("recall", json!({ "query": "第一段" }))
            .await
            .text
            .contains("第一段")
    );
}

#[tokio::test]
async fn recall_can_add_the_raw_conversation_found_by_text() {
    // FR-mem-15
    let r = rig("convo").await;
    r.s.db
        .append(anybot_store::NewEvent {
            thread_id: Some(r.s.thread),
            bot_id: Some(r.s.bot),
            ..anybot_store::NewEvent::new(
                "chat.user",
                "user",
                json!({ "text": "幫我訂週五的高鐵" }).to_string(),
            )
        })
        .await
        .unwrap();
    let without = r.call("recall", json!({ "query": "高鐵" })).await;
    assert_eq!(without.text, crate::words::NOTHING_FOUND, "notes only");
    let with = r
        .call("recall", json!({ "query": "高鐵", "conversation": true }))
        .await;
    assert!(with.text.contains("高鐵"), "{}", with.text);
}
