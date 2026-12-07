//! Tests of a turn told to go on when it stops with work left (#561).

mod unit {
    use super::super::*;

    #[test]
    fn open_notes_or_a_word_about_the_next_step_send_it_on() {
        let notes = "## 待办\n- [x] 讀演講\n- [ ] 找部落格\n- [ ] 寫成報告";
        let hint = unfinished(Some(notes), "一手內容很齊。").unwrap();
        assert!(
            hint.contains("找部落格") && hint.contains("寫成報告"),
            "{hint}"
        );
        // the run in the user's log: notes with open items and «接著補…»
        assert!(unfinished(None, "一手內容很齊，接著補 X 上的爆紅貼文與其他演講。").is_some());
        // a finished report, a question to the person, all items done: the end
        assert!(unfinished(Some("- [x] 全部"), "做完了，以下是報告。").is_none());
        assert!(unfinished(None, "接下來你想做什麼？").is_none());
        let long = format!("報告：{}接著可以再看看別的。", "內容".repeat(200));
        assert!(unfinished(None, &long).is_none());
    }
}

mod in_a_loop {
    use anybot_provider::{Request, Role};
    use serde_json::json;

    use crate::test_support::lp::lp;
    use crate::test_support::scripted::{Probe, Reply, all_text, results_in};

    // the run in the user's log: a look, then «接著補…» with nothing called: it is told to go on and finishes
    #[tokio::test]
    async fn a_turn_that_says_what_it_will_do_next_is_sent_on_and_finishes() {
        let rule = |r: &Request| {
            if all_text(r, Role::User).contains("【繼續】") {
                return Reply::text("做完了，報告如下。");
            }
            match results_in(r) {
                0 => Reply::calls(&[("c1", "act", json!({}))]),
                _ => Reply::text("一手內容很齊，接著補 X 上的貼文。"),
            }
        };
        let l = lp("go-on", vec![Probe::ok("act")], None, rule).await;
        l.say("c1", "研究").await;
        l.wait("turn.ended", 1).await;
        assert_eq!(l.ended().await["reason"], "done");
        assert_eq!(l.gw.steps().len(), 3, "the look, the stop, the finish");
        assert!(
            l.bodies("loop.hint").await[0]["text"]
                .as_str()
                .unwrap()
                .contains("【繼續】")
        );
    }

    // a plain answer without any tool is the end, as before
    #[tokio::test]
    async fn a_chat_answer_is_still_the_end() {
        let l = lp("go-on-chat", Vec::new(), None, |_: &Request| {
            Reply::text("好，我接著說：你好。")
        })
        .await;
        l.say("c1", "hi").await;
        l.wait("turn.ended", 1).await;
        assert_eq!(l.gw.steps().len(), 1);
    }

    // a model that keeps stopping is let stop after a few times
    #[tokio::test]
    async fn going_on_stops_after_a_few_times() {
        let rule = |r: &Request| match results_in(r) {
            0 => Reply::calls(&[("c1", "act", json!({}))]),
            _ => Reply::text("接著做下一步。"),
        };
        let l = lp("go-on-cap", vec![Probe::ok("act")], None, rule).await;
        l.say("c1", "做").await;
        l.wait("turn.ended", 1).await;
        assert_eq!(l.gw.steps().len(), 2 + super::super::MAX_GO_ON as usize);
    }
}
