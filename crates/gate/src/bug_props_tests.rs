//! Property tests for the fixed gate bugs (#689).

use std::path::Path;

use anybot_core::Mode;
use proptest::prelude::*;
use serde_json::{Value, json};

use super::extract::Where;
use super::judge::{Call, Judgement, judge_call};
use super::matcher::{Base, Outcome};

fn run(mode: Mode, rules: &[anybot_store::GateRule], args: &Value) -> Judgement {
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/w"));
    let call = Call {
        tool: "anybot",
        category: Some("manage"),
        args,
    };
    let at = Where {
        home,
        work,
        own: Path::new("/h/u/.anybot"),
    };
    judge_call(mode, rules, &call, &at, &Base { home, work })
}

fn allow_everything() -> anybot_store::GateRule {
    anybot_store::GateRule {
        id: 8,
        bot_id: 1,
        category: "anybot".into(),
        action: "*".into(),
        target: "*".into(),
        machine: "*".into(),
        result: "allow".into(),
        note: String::new(),
        enabled: true,
        hits: 0,
        last_hit_ms: None,
        hook: Default::default(),
    }
}

fn mode() -> impl Strategy<Value = Mode> {
    prop_oneof![Just(Mode::AllowAll), Just(Mode::Rules), Just(Mode::AskAll)]
}

proptest! {
    // bug: a822d492
    #[test]
    fn speaking_in_a_thread_through_anybot_is_always_asked_even_with_an_allow_rule(
        id in 0u32..100_000,
        verb in prop_oneof![Just("messages"), Just("regenerate"), Just("resend")],
        method in prop_oneof![Just("POST"), Just("PUT")],
        api in prop_oneof![Just(""), Just("/api")],
        slash in prop_oneof![Just(""), Just("/")],
        mode in mode(),
        with_rule in any::<bool>(),
        text in "[a-z ]{0,10}",
    ) {
        let args = json!({
            "method": method,
            "path": format!("{api}/threads/{id}/{verb}{slash}"),
            "body": { "text": text },
        });
        let rules = if with_rule { vec![allow_everything()] } else { vec![] };
        let j = run(mode, &rules, &args);
        prop_assert_eq!(j.outcome, Outcome::Ask, "{} {:?}", args, j.why);
    }

    // bug: a822d492
    #[test]
    fn an_allow_rule_never_turns_any_loosening_into_a_free_pass(
        key in prop_oneof![Just("bot.permission_mode"), Just("bot.work_dir"), Just("bot.machines"), Just("system.anything")],
        mode in mode(),
    ) {
        let args = json!({ "method": "PUT", "path": format!("/settings/{key}?bot=2"), "body": { "value": "allow_all" } });
        let j = run(mode, &[allow_everything()], &args);
        prop_assert_eq!(j.outcome, Outcome::Ask);
    }
}
