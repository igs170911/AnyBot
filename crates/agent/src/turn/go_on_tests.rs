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

    // a regular turn that gives up after calling tools is pushed to pivot and finish
    #[tokio::test]
    async fn a_regular_turn_that_bails_after_using_tools_is_nudged_to_pivot() {
        let rule = |r: &Request| {
            if all_text(r, Role::User).contains("【先換方法再試】") {
                return Reply::text("換用另一個方法已經成功完成了。");
            }
            match results_in(r) {
                0 => Reply::calls(&[("c1", "act", json!({}))]),
                _ => Reply::text("剛才失敗了。\n\n我沒辦法處理這件事，先到這裡。"),
            }
        };
        let l = lp("go-on-bail-pivot", vec![Probe::ok("act")], None, rule).await;
        l.say("c1", "幫我做完").await;
        l.wait("turn.ended", 1).await;
        assert_eq!(l.ended().await["reason"], "done");
        assert_eq!(l.gw.steps().len(), 3, "tool call, bail, pivoted finish");
        assert!(
            l.bodies("loop.hint").await[0]["text"]
                .as_str()
                .unwrap()
                .contains("【先換方法再試】")
        );
    }

    // bail pivot is capped so a model that refuses to try again does not spin forever
    #[tokio::test]
    async fn bail_pivot_stops_after_its_cap() {
        let rule = |r: &Request| match results_in(r) {
            0 => Reply::calls(&[("c1", "act", json!({}))]),
            _ => Reply::text("我沒辦法處理，請你幫我做。"),
        };
        let l = lp("go-on-bail-cap", vec![Probe::ok("act")], None, rule).await;
        l.say("c1", "做").await;
        l.wait("turn.ended", 1).await;
        assert_eq!(
            l.gw.steps().len(),
            2 + super::super::super::goal_end::MAX_BAIL_PIVOT as usize
        );
    }

    fn notes_tool() -> std::sync::Arc<dyn anybot_tools::Tool> {
        anybot_tools::builtin_tools()
            .into_iter()
            .find(|t| t.name() == "work_notes")
            .unwrap()
    }

    fn goal_hints(r: &Request) -> usize {
        all_text(r, Role::User).matches("目標還沒達成").count()
    }

    // /goal: a turn whose goal is still open goes on past the usual few times, until the goal is ticked
    #[tokio::test]
    async fn a_goal_goes_on_until_it_is_ticked() {
        let rule = |r: &Request| {
            let n = goal_hints(r);
            if results_in(r) == 0 {
                return Reply::calls(&[(
                    "n1",
                    "work_notes",
                    json!({ "notes": "- [ ] 目標：兩邊簡介都改好" }),
                )]);
            }
            let (done, last) = (results_in(r) - 1, super::super::MAX_GO_ON as usize + 2);
            match (done <= n, n >= last) {
                // the last step ticks the goal, then it reports
                (true, true) => Reply::calls(&[(
                    "n2",
                    "work_notes",
                    json!({ "notes": "- [x] 目標：兩邊簡介都改好" }),
                )]),
                (false, true) => Reply::text("兩邊都改好了，截圖在上面。"),
                // a step of work, then it stops talking as if it were done
                (true, false) => Reply::calls(&[(&format!("a{n}"), "act", json!({ "page": n }))]),
                (false, false) => Reply::text("IG 那邊還沒好。"),
            }
        };
        let l = lp(
            "go-on-goal",
            vec![notes_tool(), Probe::counted("act")],
            None,
            rule,
        )
        .await;
        l.say("c1", "/goal 兩邊簡介都改好").await;
        l.wait("turn.ended", 1).await;
        let ends = l.bodies("turn.ended").await;
        assert_eq!(ends[0]["reason"], "done", "{ends:?}");
        let hints = l.bodies("loop.hint").await;
        let goal = hints
            .iter()
            .filter(|h| h["text"].as_str().unwrap_or("").contains("目標還沒達成"))
            .count();
        assert!(goal > super::super::MAX_GO_ON as usize, "{goal}");
    }

    // /goal: a model that keeps stopping without doing anything is taken to the person, not let end
    #[tokio::test]
    async fn a_goal_that_keeps_stopping_idle_asks_the_person() {
        let rule = |r: &Request| {
            if results_in(r) == 0 {
                return Reply::calls(&[(
                    "n1",
                    "work_notes",
                    json!({ "notes": "- [ ] 目標：做完" }),
                )]);
            }
            Reply::text("還沒好。")
        };
        let l = lp("go-on-goal-idle", vec![notes_tool()], None, rule).await;
        l.say("c1", "/goal 做完").await;
        l.wait("loop.paused", 1).await;
        let paused = l.bodies("loop.paused").await;
        assert_eq!(paused[0]["kind"], "stuck", "{paused:?}");
        assert!(
            paused[0]["reason"]
                .as_str()
                .unwrap()
                .contains("stuck_goal_idle")
        );
    }
}

mod goal {
    use super::super::*;

    #[test]
    fn only_an_open_item_that_starts_with_the_goal_word_is_the_goal() {
        assert_eq!(
            open_goal(Some("- [ ] 先看\n- [ ] 目標：IG 改好")).as_deref(),
            Some("IG 改好")
        );
        assert_eq!(open_goal(Some("* [ ] 目標: 做完")).as_deref(), Some("做完"));
        assert!(open_goal(Some("- [x] 目標：IG 改好")).is_none());
        assert!(open_goal(Some("- [ ] 找目標：x")).is_none());
        assert!(open_goal(None).is_none());
    }
}
