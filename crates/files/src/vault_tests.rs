//! Tests of what `vault_list` may say about a saved secret.

use anybot_store::SecretInfo;
use serde_json::{Value, json};

use super::{KINDS, for_bot, line, matches, part};

fn info(kind: &str, name: &str, meta: Value) -> SecretInfo {
    SecretInfo {
        id: 7,
        kind: kind.into(),
        name: name.into(),
        env_name: None,
        hint: String::new(),
        meta,
        bots: Vec::new(),
        created_ms: 0,
        updated_ms: 0,
        last_used: None,
        used_by: Vec::new(),
    }
}

#[test]
fn an_empty_value_is_left_out_of_a_part() {
    assert_eq!(part("網站", ""), None);
    assert_eq!(part("網站", "a.com").as_deref(), Some("網站 a.com"));
}

// FR-sec-9
#[test]
fn a_login_line_names_sites_and_user_but_nothing_else() {
    let mut s = info(
        "login",
        "mail",
        json!({"sites": ["a.com", "b.com"], "username": "me", "password": "never-shown"}),
    );
    s.hint = "work account".into();
    let l = line(&s);
    assert!(l.starts_with("#7 [login] mail  "), "{l}");
    assert!(
        l.contains("網站 a.com, b.com | 帳號 me | 提示 work account"),
        "{l}"
    );
    assert!(!l.contains("never-shown"));
}

#[test]
fn a_card_line_has_brand_last_four_and_expiry() {
    let s = info(
        "card",
        "visa",
        json!({"brand": "Visa", "last4": "4242", "expiry": "12/29"}),
    );
    let l = line(&s);
    assert!(
        l.contains("卡別 Visa | 末四碼 4242 | 有效期限 12/29"),
        "{l}"
    );
}

#[test]
fn a_command_key_line_names_its_variable() {
    let mut s = info("command_key", "gh", json!({}));
    s.env_name = Some("GH_TOKEN".into());
    assert!(line(&s).ends_with("環境變數 GH_TOKEN"));
}

#[test]
fn a_secret_with_nothing_to_show_has_no_trailing_space() {
    let l = line(&info("contact", "home", json!({})));
    assert_eq!(l, "#7 [contact] home");
}

#[test]
fn a_command_key_is_for_the_bots_ticked_and_others_are_for_all() {
    let mut key = info("command_key", "k", json!({}));
    key.bots = vec![3];
    assert!(for_bot(&key, 3));
    assert!(!for_bot(&key, 4));
    assert!(for_bot(&info("login", "l", json!({})), 4));
}

// FR-sec-4
#[test]
fn service_keys_are_never_matched() {
    assert!(!KINDS.contains(&"service_key"));
    assert!(!matches(
        &info("service_key", "internal", json!({})),
        None,
        ""
    ));
}

#[test]
fn a_kind_filter_keeps_only_that_kind() {
    let login = info("login", "l", json!({}));
    assert!(matches(&login, Some("login"), ""));
    assert!(!matches(&login, Some("card"), ""));
}

#[test]
fn a_query_matches_any_shown_field_without_regard_to_case() {
    let s = info(
        "login",
        "mail",
        json!({"sites": ["Example.COM"], "username": "Dan"}),
    );
    assert!(matches(&s, None, "example.com"));
    assert!(matches(&s, None, "DAN"));
    assert!(matches(&s, None, "mail"));
    assert!(!matches(&s, None, "other"));
}
