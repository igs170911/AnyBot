//! Property tests for the fixed "stops with work left" bug (#689).

use super::unfinished;
use proptest::prelude::*;

proptest! {
    // bug: eab2d6ce
    #[test]
    fn notes_with_an_open_item_always_send_the_model_on_and_all_done_notes_never_do(
        done in proptest::collection::vec("[a-z]{1,6}", 0..4),
        open in proptest::collection::vec("[a-z]{1,6}", 0..4),
        bullet in prop_oneof![Just("-"), Just("*")],
        said in "[a-z ，。]{0,30}",
    ) {
        let mut notes: Vec<String> = done.iter().map(|d| format!("{bullet} [x] {d}")).collect();
        notes.extend(open.iter().map(|o| format!("{bullet} [ ] {o}")));
        let got = unfinished(Some(&notes.join("\n")), &said, false);
        if !open.is_empty() {
            let hint = got.expect("an open item sends it on");
            prop_assert!(hint.contains(open[0].as_str()), "{hint}");
        } else {
            // no open item and nothing said about a next step: this is the end
            prop_assert!(got.is_none());
        }
    }

    // bug: eab2d6ce
    #[test]
    fn a_question_or_a_long_report_is_never_nudged_even_when_it_names_a_next_step(
        pre in "[a-z ]{0,20}", word in prop_oneof![Just("接著"), Just("接下來"), Just("下一步"), Just("我先")],
        mark in prop_oneof![Just("?"), Just("？")], long in 0usize..2,
    ) {
        let question = format!("{pre}{word}做什麼{mark}");
        prop_assert!(unfinished(None, &question, false).is_none());
        let report = format!("{}{word}", "內容".repeat(130 + long));
        prop_assert!(unfinished(None, &report, false).is_none());
    }

    // bug: eab2d6ce
    #[test]
    fn a_short_answer_that_only_says_what_comes_next_is_sent_on(
        pre in "[a-z ，]{0,20}", word in prop_oneof![Just("接著"), Just("接下來"), Just("下一步"), Just("我先")],
        post in "[a-z ]{0,20}",
    ) {
        let said = format!("{pre}{word}{post}。");
        prop_assert!(unfinished(None, &said, false).is_some());
    }

    // INV-job-1
    #[test]
    fn a_deferred_report_promise_is_always_nudged_without_an_auto_wake_job_and_allowed_with_one(
        pre in "[a-z0-9 ]{0,24}",
        cue in prop_oneof![Just("產完"), Just("跑完"), Just("做完"), Just("完成後"), Just("好了")],
        mid in prop_oneof![Just(""), Just("我"), Just("，我"), Just("就")],
        notify in prop_oneof![Just("跟你說"), Just("再跟你說"), Just("通知你"), Just("再通知你"), Just("再回報"), Just("再傳給你")],
    ) {
        let said = format!("{pre}，{cue}{mid}{notify}。");
        let got = unfinished(None, &said, false);
        prop_assert_eq!(got.as_deref(), Some(crate::goal_words::GO_ON_DEFERRED_NO_JOB));
        prop_assert!(unfinished(None, &said, true).is_none());
    }

    // INV-turn-10
    #[test]
    fn however_long_the_way_was_its_last_paragraph_decides(
        way in prop::collection::vec("[a-z，。]{40,80}", 6..12),
        lead in prop_oneof![Just("接下來"), Just("下一則"), Just("我接著"), Just("**下一步")],
        rest in "[a-z ，]{0,40}",
        to_person in prop_oneof![Just("你看看"), Just("可以嗎"), Just("？")],
    ) {
        let way = way.join("\n\n");
        let on = format!("{way}\n\n{lead}{rest}。");
        prop_assert!(unfinished(None, &on, false).is_some());
        let over = format!("{way}\n\n{lead}{rest}{to_person}。");
        prop_assert!(unfinished(None, &over, false).is_none());
        let done = format!("{on}\n\n{rest}。");
        prop_assert!(unfinished(None, &done, false).is_none());
    }
}
