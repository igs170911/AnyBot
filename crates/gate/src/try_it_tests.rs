//! Tests of the 「試試看」 box: each category is judged with the rules as if a Bot asked, and nothing runs.

use anybot_core::Mode;
use anybot_store::{NewGateRule, Target};
use anybot_tools::test_support::{Setup, setup};

use super::*;
use crate::judge::{Judgement, Why};
use crate::matcher::Outcome;

async fn gate(name: &str) -> (PermissionGate, Setup) {
    let s = setup(name, 1).await;
    (PermissionGate::new(s.db.clone(), "/h/u".into()), s)
}

async fn rule(s: &Setup, category: &str, action: &str, target: &str, result: &str) -> i64 {
    let r = NewGateRule {
        category: category.into(),
        action: action.into(),
        target: target.into(),
        machine: "*".into(),
        result: result.into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    };
    s.db.gate_add_rule(s.bot, r).await.unwrap().id
}

async fn mode(s: &Setup, m: &str) {
    s.db.set_setting("bot.permission_mode", Target::Bot(s.bot), m.into(), "t")
        .await
        .unwrap();
}

async fn judged(
    g: &PermissionGate,
    s: &Setup,
    category: &str,
    action: &str,
    text: &str,
) -> Judgement {
    let input = TryInput {
        category: category.into(),
        action: action.into(),
        text: text.into(),
    };
    g.try_input(s.bot, &input).await.unwrap()
}

#[tokio::test]
async fn a_file_rule_decides_and_names_itself() {
    let (g, s) = gate("try-file").await;
    let id = rule(&s, "file", "read", "/data/**", "allow").await;
    let j = judged(&g, &s, "file", "read", "/data/a.txt").await;
    assert_eq!(
        (j.outcome, j.why, j.rule),
        (Outcome::Allow, Why::Rule, Some(id))
    );
    assert_eq!(j.results[0].0.target, "/data/a.txt");
    assert_eq!(j.results[0].0.action, "read");
}

#[tokio::test]
async fn a_file_action_the_box_does_not_know_is_read() {
    let (g, s) = gate("try-file-action").await;
    rule(&s, "file", "read", "/data/**", "allow").await;
    let j = judged(&g, &s, "file", "chmod", "/data/a").await;
    assert_eq!(j.results[0].0.action, "read");
    assert_eq!(j.outcome, Outcome::Allow);
    let j = judged(&g, &s, "file", "delete", "/data/a").await;
    assert_eq!(j.results[0].0.action, "delete");
}

#[tokio::test]
async fn a_path_nobody_covers_is_asked_with_no_rule() {
    let (g, s) = gate("try-norule").await;
    let j = judged(&g, &s, "file", "write", "/somewhere/else").await;
    assert_eq!(
        (j.outcome, j.why, j.rule),
        (Outcome::Ask, Why::NoRule, None)
    );
}

#[tokio::test]
async fn the_home_sign_and_surrounding_blanks_are_resolved_in_a_path() {
    let (g, s) = gate("try-home").await;
    rule(&s, "file", "read", "/h/u/notes/**", "allow").await;
    let j = judged(&g, &s, "file", "read", "  ~/notes/a.md  ").await;
    assert_eq!(j.results[0].0.target, "/h/u/notes/a.md");
    assert_eq!(j.outcome, Outcome::Allow);
}

#[tokio::test]
async fn anybots_own_data_is_blocked_whatever_the_mode() {
    let (g, s) = gate("try-own").await;
    mode(&s, "allow_all").await;
    let own = anybot_tools::paths::data_dir(&s.db).join("master.key");
    let j = judged(&g, &s, "file", "read", &own.to_string_lossy()).await;
    assert_eq!(
        (j.outcome, j.why, j.rule),
        (Outcome::Block, Why::OwnData, None)
    );
    assert_eq!(j.results[0].1.outcome, Outcome::Block);
}

#[tokio::test]
async fn the_mode_overrides_rules_the_way_it_does_for_a_bot() {
    let (g, s) = gate("try-mode").await;
    let id = rule(&s, "file", "read", "/data/**", "allow").await;
    rule(&s, "file", "read", "/secret/**", "block").await;
    mode(&s, "allow_all").await;
    let j = judged(&g, &s, "file", "read", "/secret/x").await;
    assert_eq!((j.outcome, j.why), (Outcome::Allow, Why::AllowAll));
    mode(&s, "ask_all").await;
    let j = judged(&g, &s, "file", "read", "/data/x").await;
    assert_eq!((j.outcome, j.why), (Outcome::Ask, Why::AskAll));
    let j = judged(&g, &s, "file", "read", "/secret/x").await;
    assert_eq!(
        j.outcome,
        Outcome::Block,
        "block rules still block when everything is asked"
    );
    assert_eq!(j.mode, Mode::AskAll);
    mode(&s, "rules").await;
    let j = judged(&g, &s, "file", "read", "/data/x").await;
    assert_eq!(j.rule, Some(id));
}

#[tokio::test]
async fn a_browser_input_is_a_url_with_optional_text_words() {
    let (g, s) = gate("try-browser").await;
    rule(&s, "browser", "open", "example.com", "allow").await;
    let j = judged(&g, &s, "browser", "open", "https://example.com/page").await;
    assert_eq!(j.outcome, Outcome::Allow);
    assert_eq!(j.results[0].0.target, "example.com");
    let j = judged(
        &g,
        &s,
        "browser",
        "type",
        "https://example.com text:Hello World",
    )
    .await;
    assert_eq!(j.results[0].0.action, "type");
    assert_eq!(j.results[0].0.text, "hello world");
    let j = judged(&g, &s, "browser", "fly", "https://other.org").await;
    assert_eq!(j.results[0].0.action, "open");
    assert_eq!(j.results[0].0.target, "other.org");
}

#[tokio::test]
async fn screen_input_is_look_or_operate() {
    let (g, s) = gate("try-screen").await;
    let look = judged(&g, &s, "screen", "look", "Firefox").await;
    assert_eq!(
        (look.results[0].0.category, look.results[0].0.action),
        ("screen", "look")
    );
    let any = judged(&g, &s, "screen", "anything", "Firefox").await;
    assert_eq!(any.results[0].0.action, "operate");
    assert_eq!(any.results[0].0.target, "firefox");
}

#[tokio::test]
async fn mcp_attachment_secret_and_other_categories_each_get_their_action() {
    let (g, s) = gate("try-others").await;
    for (category, want) in [
        ("mcp", ("mcp", "call")),
        ("attachment", ("attachment", "upload")),
        ("secret", ("secret", "list")),
        ("tool", ("tool", "run")),
        ("whatever", ("tool", "run")),
    ] {
        let j = judged(&g, &s, category, "", "thing").await;
        let a = &j.results[0].0;
        assert_eq!((a.category, a.action), want, "{category}");
        assert_eq!(a.target, "thing");
    }
}

#[tokio::test]
async fn a_command_is_judged_like_a_shell_call_and_a_blocked_one_names_its_rule() {
    let (g, s) = gate("try-command").await;
    let j = judged(&g, &s, "command", "", "cat ~/.ssh/id_rsa").await;
    assert_eq!(j.outcome, Outcome::Block);
    assert!(j.rule.is_some());
    let j = judged(&g, &s, "command", "", "  echo hi  ").await;
    assert_ne!(j.outcome, Outcome::Block);
}

#[tokio::test]
async fn the_template_bot_zero_can_be_tried_too() {
    let (g, s) = gate("try-template").await;
    let input = TryInput {
        category: "file".into(),
        action: "read".into(),
        text: "/x".into(),
    };
    let j = g.try_input(0, &input).await.unwrap();
    assert_eq!(j.results[0].0.target, "/x");
    assert_eq!(j.mode, g.try_input(s.bot, &input).await.unwrap().mode);
}
