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

mod classify {
    use super::super::anybot::{Kind, classify};
    use proptest::prelude::*;
    use serde_json::json;

    const SAFE: [&str; 10] = [
        "bots",
        "groups",
        "memory",
        "tasks",
        "threads",
        "face-presets",
        "files",
        "schedule",
        "search",
        "usage",
    ];

    proptest! {
        // bug: 3e24df1f
        #[test]
        fn a_request_that_is_not_on_the_safe_list_is_a_loosening_so_a_new_route_is_asked_about_by_default(
            first in "[a-z]{3,10}", rest in proptest::collection::vec("[a-z0-9]{1,5}", 0..3),
            method in prop_oneof![Just("POST"), Just("PUT"), Just("PATCH"), Just("DELETE")],
        ) {
            prop_assume!(!SAFE.contains(&first.as_str()) && !["settings", "skills", "push", "gate", "manage"].contains(&first.as_str()));
            let path = format!("/{first}/{}", rest.join("/"));
            prop_assert_eq!(classify(method, &path, &json!({})), Kind::Loosen, "{} {}", method, path);
        }

        // bug: 3e24df1f
        #[test]
        fn a_read_is_always_a_read_and_a_plain_change_to_a_safe_family_is_not_a_loosening(
            family in prop_oneof![Just("memory"), Just("tasks"), Just("schedule"), Just("usage"), Just("search")],
            id in 0u32..1000,
        ) {
            prop_assert_eq!(classify("GET", &format!("/{family}/{id}"), &json!({})), Kind::Read);
            prop_assert_eq!(classify("PUT", &format!("/api/{family}/{id}/"), &json!({})), Kind::Change);
        }
    }
}
