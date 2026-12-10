//! Property tests for the fixed Anthropic request bugs (#689).

use super::request::body;
use crate::{Request, Thinking};
use proptest::prelude::*;

fn level() -> impl Strategy<Value = Thinking> {
    prop_oneof![
        Just(Thinking::Auto),
        Just(Thinking::Fast),
        Just(Thinking::Balanced),
        Just(Thinking::Deep),
    ]
}

fn family() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just("opus"), Just("sonnet"), Just("haiku")]
}

proptest! {
    // bug: d7f1597c
    #[test]
    fn a_model_from_4_6_on_never_gets_a_fixed_thinking_budget(
        fam in family(), major in 4u32..9, minor in 0u32..10, t in level(), cap in 1u32..60000,
    ) {
        prop_assume!(major > 4 || minor >= 6);
        let mut r = Request::ask(format!("claude-{fam}-{major}-{minor}"), "hi");
        r.thinking = t;
        r.max_tokens = Some(cap);
        let text = body(&r).to_string();
        prop_assert!(!text.contains("budget_tokens"), "{text}");
        prop_assert!(!text.contains("\"enabled\""), "{text}");
    }

    // bug: d7f1597c
    #[test]
    fn an_older_model_keeps_the_budget_and_room_for_the_answer_on_top(
        fam in family(), minor in 0u32..6, t in level(), cap in 1u32..60000,
    ) {
        let mut r = Request::ask(format!("claude-{fam}-4-{minor}"), "hi");
        r.thinking = t;
        r.max_tokens = Some(cap);
        let b = body(&r);
        let on = !matches!(t, Thinking::Auto | Thinking::Fast);
        if on {
            let budget = b["thinking"]["budget_tokens"].as_u64().unwrap_or(0);
            prop_assert!(budget > 0, "{b}");
            prop_assert!(b["max_tokens"].as_u64().unwrap_or(0) > budget, "{b}");
        } else {
            prop_assert!(b.get("thinking").is_none(), "{b}");
        }
    }
}
