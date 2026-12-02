//! Tests of the settings registry.

use super::*;
use serde_json::json;

#[test]
fn every_setting_has_default_and_label() {
    let mut seen = std::collections::HashSet::new();
    for d in SETTINGS {
        assert!(seen.insert(d.key), "duplicate key {}", d.key);
        for lang in [Lang::ZhTw, Lang::En] {
            assert!(
                !d.label(lang).is_empty() && !d.help(lang).is_empty(),
                "{}",
                d.key
            );
        }
        assert_eq!(validate(d.key, &d.default_value()), Ok(()), "{}", d.key);
    }
}

// FR-bot-21
/// NFR-bot-2: made from the registry, so a new setting is covered the day it is added.
#[test]
fn every_setting_refuses_its_refused_values_and_takes_its_default() {
    for d in SETTINGS {
        assert_eq!(d.check(&d.default_value()), Ok(()), "{}", d.key);
        for bad in d.refused_values() {
            assert!(d.check(&bad).is_err(), "{} took {bad}", d.key);
            assert!(validate(d.key, &bad).is_err(), "{} took {bad}", d.key);
        }
        if let SettingKind::Int { min, max, .. } = d.kind {
            assert_eq!(d.check(&json!(min)), Ok(()), "{}", d.key);
            assert_eq!(d.check(&json!(max)), Ok(()), "{}", d.key);
        }
    }
}

#[test]
fn permission_mode_is_validated() {
    for ok in ["ask_all", "rules", "allow_all"] {
        assert_eq!(validate("bot.permission_mode", &json!(ok)), Ok(()));
    }
    assert!(validate("bot.permission_mode", &json!("yolo")).is_err());
    assert!(validate("bot.permission_mode", &json!(1)).is_err());
    assert!(validate("bot.max_threads", &json!(0)).is_err());
    assert!(validate("bot.max_threads", &json!(11)).is_err());
    assert_eq!(validate("bot.max_threads", &json!(10)), Ok(()));
    assert!(validate("bot.stuck_action", &json!("ask")).is_ok());
    assert!(validate("bot.tools.files", &json!("yes")).is_err());
}

#[test]
fn messages_are_readable() {
    assert_eq!(
        validate("server.port", &json!(80)).unwrap_err().to_string(),
        "超出範圍：1024～65535"
    );
    assert_eq!(
        validate("system.timezone", &json!("Mars/Base"))
            .unwrap_err()
            .to_string(),
        "不認得的時區"
    );
    assert_eq!(validate("system.timezone", &json!("Asia/Taipei")), Ok(()));
    assert!(validate("server.port", &json!("80")).is_err());
    assert!(validate("nope", &json!(1)).is_err());
}

#[test]
fn the_areas_are_joined_in_order_into_the_whole_list() {
    let joined = joined();
    assert_eq!(joined.len(), COUNT);
    assert_eq!(joined[0].key, AREAS[0][0].key);
    let last = AREAS[AREAS.len() - 1];
    assert_eq!(joined[COUNT - 1].key, last[last.len() - 1].key);
    assert!(joined.iter().zip(ALL.iter()).all(|(a, b)| a.key == b.key));
}

#[test]
fn a_wrong_bool_has_its_own_message_code() {
    assert_eq!(
        SettingError::WrongType("bool").parts().0,
        "setting_wrong_bool"
    );
}
