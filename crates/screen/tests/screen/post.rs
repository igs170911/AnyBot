//! Sending with the user's own login on the desktop (#685): a send is found by its word or by ctrl+Enter, a second one
//! at the same address is refused, a send the screen does not show is not written down, and a program with no
//! address is never blocked.

use std::sync::Arc;
use std::time::Duration;

use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_store::{DESKTOP_PROFILE, NewBrowserPost, PostFilter, Repeat};
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use serde_json::{Value, json};

const URL: &str = "https://www.threads.net/@a/post/X1/?utm_source=x";
const KEY: &str = "threads.net/@a/post/X1";
const WORDS: &str = "Nice post, thanks for sharing";

fn scene(url: &str) -> String {
    format!(
        r#"{{"width": 800, "height": 600, "start": "compose", "screens": {{
  "compose": {{ "program": "Google-chrome", "title": "Threads", "elements": [
    {{"key":"bar","role":"entry","name":"Address and search bar","rect":[100,40,500,30],"value":"{url}"}},
    {{"key":"box","role":"text field","name":"Write a reply","rect":[100,100,500,80]}},
    {{"key":"send","role":"button","name":"發佈","rect":[100,200,100,40],"goto":"posted"}},
    {{"key":"quiet","role":"button","name":"回覆","rect":[220,200,100,40],"goto":"blank"}},
    {{"key":"stuck","role":"button","name":"Post","rect":[340,200,100,40]}},
    {{"key":"cancel","role":"button","name":"Cancel","rect":[460,200,100,40]}}
  ]}},
  "posted": {{ "program": "Google-chrome", "title": "Threads", "elements": [
    {{"key":"bar","role":"entry","name":"Address and search bar","rect":[100,40,500,30],"value":"{url}"}},
    {{"key":"mine","role":"label","name":"{WORDS}","rect":[100,100,500,40]}}
  ]}},
  "blank": {{ "program": "Google-chrome", "title": "Threads", "elements": [
    {{"key":"bar","role":"entry","name":"Address and search bar","rect":[100,40,500,30],"value":"{url}"}},
    {{"key":"gap","role":"label","name":"Loading","rect":[100,100,500,40]}}
  ]}},
  "notes": {{ "program": "Gedit", "title": "Notes", "elements": [
    {{"key":"pad","role":"text field","name":"Text","rect":[100,100,500,80]}},
    {{"key":"send","role":"button","name":"送出","rect":[100,200,100,40]}}
  ]}}
}}}}"#
    )
}

struct Rig {
    fake: FakeScreen,
    setup: Setup,
    tool: Arc<dyn Tool>,
}

async fn rig(name: &str, start: &str) -> Rig {
    rig_at(name, start, URL).await
}

async fn rig_at(name: &str, start: &str, address: &str) -> Rig {
    let fake = FakeScreen::new(&scene(address));
    fake.show(start);
    let screen =
        Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    Rig {
        fake,
        setup: setup(name, 0).await,
        tool,
    }
}

impl Rig {
    async fn call(&self, args: Value) -> ToolOutput {
        let (ctx, _stop) = self.setup.ctx("c1");
        self.tool.run(args, ctx).await
    }

    /// Look, type the words into the box, and press `then`.
    async fn reply(&self, then: Value) -> ToolOutput {
        self.call(json!({"action": "screenshot"})).await;
        let typed = self
            .call(json!({"action": "type", "name": "Write a reply", "text": WORDS}))
            .await;
        assert!(!typed.is_error, "{}", typed.text);
        self.call(then).await
    }

    async fn posts(&self) -> Vec<anybot_store::BrowserPost> {
        let all = self.setup.db.browser_posts(PostFilter::default()).await;
        all.unwrap_or_default()
    }

    fn clicks(&self) -> usize {
        self.fake
            .acts()
            .iter()
            .filter(|a| matches!(a, anybot_screen::Act::Click { .. }))
            .count()
    }
}

// FR-br-16, FR-br-17, FR-br-20
#[tokio::test]
async fn a_send_by_its_word_is_read_back_and_written_down_by_bot_and_address() {
    let r = rig("post-by-name", "compose").await;
    let out = r.reply(json!({"action": "click", "name": "發佈"})).await;
    assert!(
        !out.is_error && out.text.contains("已確認送出"),
        "{}",
        out.text
    );
    let posts = r.posts().await;
    assert_eq!(posts.len(), 1);
    let p = &posts[0];
    assert_eq!((p.profile_id, p.bot_id), (DESKTOP_PROFILE, r.setup.bot));
    assert_eq!(
        (p.post_url.as_str(), p.site.as_str()),
        (KEY, "www.threads.net")
    );
    assert_eq!(p.text, WORDS);
}

// FR-br-17
#[tokio::test]
async fn a_second_reply_at_the_same_address_is_refused_and_nothing_is_clicked() {
    let r = rig("post-twice", "compose").await;
    r.reply(json!({"action": "click", "name": "發佈"})).await;
    let clicks = r.clicks();
    // the page is back at the same article with words in the box
    r.fake.show("compose");
    r.call(json!({"action": "screenshot"})).await;
    let again = r.call(json!({"action": "click", "name": "發佈"})).await;
    assert!(
        again.is_error && again.text.contains("已經在這個頁面回過"),
        "{}",
        again.text
    );
    assert_eq!(r.clicks(), clicks);
    assert_eq!(r.posts().await.len(), 1);
    // another Bot's account is another account
    let other = Setup {
        db: r.setup.db.clone(),
        bot: r.setup.bot + 1,
        thread: r.setup.thread,
    };
    let found = other
        .db
        .recent_desktop_post(other.bot, KEY, Repeat::at(KEY, WORDS, 60))
        .await;
    assert!(found.is_ok_and(|f| f.is_none()));
}

// FR-br-17, INV-br-3
#[tokio::test]
async fn one_new_post_after_another_goes_out_from_the_same_home_page() {
    let r = rig_at("post-home", "compose", "https://www.threads.net/").await;
    r.reply(json!({"action": "click", "name": "發佈"})).await;
    r.fake.show("compose");
    r.call(json!({"action": "screenshot"})).await;
    // the same words again right away are a slip
    let again = r.call(json!({"action": "click", "name": "發佈"})).await;
    assert!(
        again.is_error && again.text.contains("剛剛已經送出"),
        "{}",
        again.text
    );
    r.call(json!({"action": "type", "name": "Write a reply", "text": "Another post, later on"}))
        .await;
    let next = r.call(json!({"action": "click", "name": "發佈"})).await;
    assert!(!next.is_error, "{}", next.text);
}

// FR-br-16, FR-br-17
#[tokio::test]
async fn ctrl_enter_in_a_box_with_words_is_a_send_and_is_refused_after_a_post() {
    let r = rig("post-by-key", "compose").await;
    let out = r.reply(json!({"action": "key", "key": "ctrl+Enter"})).await;
    // the words stay in the box: detected as a send, read back as not sent, nothing written down
    assert!(out.text.contains("輸入框裡還有你的字"), "{}", out.text);
    assert!(r.posts().await.is_empty());
    let row = NewBrowserPost {
        profile_id: DESKTOP_PROFILE,
        bot_id: r.setup.bot,
        thread_id: r.setup.thread,
        site: "www.threads.net".into(),
        post_url: KEY.into(),
        sent_url: String::new(),
        text: WORDS.into(),
    };
    assert!(r.setup.db.record_browser_post(row, 60).await.is_ok());
    // the screen moves on (the same key onto the same screen is not sent again, 3b)
    r.call(json!({"action": "scroll"})).await;
    let keys = r.fake.acts().len();
    let again = r.call(json!({"action": "key", "key": "ctrl+Enter"})).await;
    assert!(
        again.is_error && again.text.contains("已經在這個頁面回過"),
        "{}",
        again.text
    );
    assert_eq!(r.fake.acts().len(), keys);
}

// FR-br-20
#[tokio::test]
async fn a_send_the_screen_does_not_show_is_not_written_down_and_is_told_to_check() {
    let r = rig("post-unconfirmed", "compose").await;
    let out = r.reply(json!({"action": "click", "name": "回覆"})).await;
    assert!(out.text.contains("還沒確認送出"), "{}", out.text);
    assert!(r.posts().await.is_empty());
}

// FR-br-16
#[tokio::test]
async fn buttons_that_are_not_sends_and_empty_boxes_are_left_alone() {
    let r = rig("post-not-a-send", "compose").await;
    r.call(json!({"action": "screenshot"})).await;
    // a send word with nothing written is a button that opens a box, not a send
    let out = r.call(json!({"action": "click", "name": "發佈"})).await;
    assert!(
        !out.is_error && !out.text.contains("確認送出"),
        "{}",
        out.text
    );
    let r = rig("post-cancel", "compose").await;
    let out = r.reply(json!({"action": "click", "name": "Cancel"})).await;
    assert!(!out.text.contains("送出"), "{}", out.text);
    assert!(r.posts().await.is_empty());
}

// FR-br-17
#[tokio::test]
async fn a_program_with_no_address_is_never_blocked_and_says_nothing_was_checked() {
    let r = rig("post-no-address", "notes").await;
    r.call(json!({"action": "screenshot"})).await;
    r.call(json!({"action": "type", "name": "Text", "text": WORDS}))
        .await;
    for _ in 0..2 {
        r.call(json!({"action": "scroll"})).await;
        let out = r.call(json!({"action": "click", "name": "送出"})).await;
        assert!(!out.is_error && out.text.contains("沒有查"), "{}", out.text);
    }
    assert!(r.posts().await.is_empty());
}

// FR-br-17
#[tokio::test]
async fn a_browser_whose_address_cannot_be_read_is_told_by_its_title_and_the_words() {
    let r = rig_at("post-by-title", "compose", "").await;
    let out = r.reply(json!({"action": "click", "name": "發佈"})).await;
    assert!(
        out.text.contains("已確認送出") && out.text.contains("視窗標題"),
        "{}",
        out.text
    );
    assert_eq!(r.posts().await.len(), 1);
    // the same words at the same title: a repeat
    r.fake.show("compose");
    r.call(json!({"action": "screenshot"})).await;
    let again = r.call(json!({"action": "click", "name": "發佈"})).await;
    assert!(
        again.is_error && again.text.contains("已經在這個頁面回過"),
        "{}",
        again.text
    );
    // other words at a page with the same title (a feed) are not
    r.call(json!({"action": "type", "name": "Write a reply", "text": "Another thought entirely"}))
        .await;
    let other = r.call(json!({"action": "click", "name": "回覆"})).await;
    assert!(
        !other.is_error && other.text.contains("還沒確認送出"),
        "{}",
        other.text
    );
}
