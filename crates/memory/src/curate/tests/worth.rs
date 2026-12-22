//! When next to nothing was said, no model is asked, and nothing said is lost (INV-curate-3).

use proptest::prelude::*;

use super::*;

/// `n` words of the person that tell message `i` apart.
fn said(i: usize, n: usize) -> String {
    let more = "字".repeat(n.saturating_sub(1));
    format!("m{i}x{more}")
}

async fn read_once(sizes: &[usize]) {
    let r = rig("worth").await;
    let mut waiting = 0;
    let mut asks = 0;
    for (i, n) in sizes.iter().enumerate() {
        r.chat(&said(i, *n), "好").await;
        r.model.says(&["[]"]);
        r.cur.curate_if_worth(r.s.thread).await.unwrap();
        waiting += n;
        if waiting >= WORTH_WORDS {
            waiting = 0;
            asks += 1;
        }
        assert_eq!(r.model.count(), asks, "after message {i} of {sizes:?}");
    }
    r.model.says(&["[]"]);
    r.cur.before_summary(r.s.thread).await;
    let asked = r.model.asked.lock().unwrap();
    for i in 0..sizes.len() {
        let times = asked.iter().filter(|a| a.1.contains(&format!("m{i}x")));
        assert_eq!(times.count(), 1, "message {i} of {sizes:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 16, ..ProptestConfig::default() })]
    // INV-curate-3
    #[test]
    fn little_said_waits_and_every_message_is_read_exactly_once(
        sizes in proptest::collection::vec(1usize..7, 1..7),
    ) {
        tokio::runtime::Runtime::new().unwrap().block_on(read_once(&sizes));
    }
}

#[tokio::test]
async fn a_thank_you_after_the_work_asks_no_model() {
    for text in ["好", "謝謝", "OK 謝謝", "go on", "👍"] {
        let r = rig("worth-thanks").await;
        r.chat(text, "不客氣，還有需要再跟我說。").await;
        r.model.says(&["[]"]);
        r.cur.curate_if_worth(r.s.thread).await.unwrap();
        assert_eq!(r.model.count(), 0, "{text}");
    }
}

#[tokio::test]
async fn a_short_word_that_set_work_going_is_read() {
    let r = rig("worth-work").await;
    r.say("chat.user", "繼續").await;
    let mut e = NewEvent::new(
        "tool.finished",
        "bot",
        json!({ "id": "c1", "name": "shell", "outcome": "done", "text": "deployed v2 to 10.0.0.5" })
            .to_string(),
    );
    e.bot_id = Some(r.s.bot);
    e.thread_id = Some(r.s.thread);
    r.s.db.append(e).await.unwrap();
    r.say("text.done", "部署好了").await;
    r.model.says(&["[]"]);
    r.cur.curate_if_worth(r.s.thread).await.unwrap();
    assert_eq!(r.model.count(), 1);
}
