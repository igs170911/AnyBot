//! Tests of matching and precedence (FR-gate-4, 5, NFR-gate-2).

use std::path::Path;

use anybot_store::GateRule;

use super::*;
use crate::extract::{Where, extract};

fn rule(id: i64, result: &str, category: &str, action: &str, target: &str) -> GateRule {
    GateRule {
        id,
        bot_id: 1,
        category: category.into(),
        action: action.into(),
        target: target.into(),
        machine: "*".into(),
        result: result.into(),
        note: String::new(),
        enabled: true,
        hits: 0,
        last_hit_ms: None,
        hook: Default::default(),
    }
}

const HOME: &str = "/h/u";
const WORK: &str = "/h/u/AnyBot/B";

fn at() -> Where<'static> {
    Where {
        home: Path::new(HOME),
        work: Path::new(WORK),
        own: Path::new("/nowhere/anybot-data"),
    }
}

fn base() -> Base<'static> {
    Base {
        home: Path::new(HOME),
        work: Path::new(WORK),
    }
}

/// The strongest outcome over all actions of a call.
fn outcome(rules: &[GateRule], tool: &str, args: &serde_json::Value) -> Outcome {
    let e = extract(tool, None, args, &at());
    e.actions
        .iter()
        .map(|a| judge(rules, a, &e.machine, &base()).outcome)
        .max_by_key(|o| o.strength())
        .unwrap_or(Outcome::Ask)
}

fn shell(rules: &[GateRule], line: &str) -> Outcome {
    outcome(rules, "shell", &serde_json::json!({ "command": line }))
}

fn defaults() -> Vec<GateRule> {
    vec![
        rule(1, "block", "file", "*", "~/.ssh/**"),
        rule(2, "block", "file", "*", "**/.env*"),
        rule(3, "block", "command", "run", "sudo"),
        rule(4, "block", "command", "run", "rm -rf /"),
        rule(5, "block", "command", "run", "rm -rf ~"),
        rule(6, "allow", "command", "run", "ls"),
        rule(7, "allow", "command", "run", "cat"),
        rule(8, "allow", "command", "run", "git status"),
        rule(9, "allow", "file", "read", "{workdir}/**"),
        rule(10, "allow", "command", "run", "git commit"),
    ]
}

// FR-gate-5
#[test]
fn block_beats_ask_beats_allow_whatever_the_order() {
    let a = rule(1, "allow", "file", "read", "/x/**");
    let b = rule(2, "block", "file", "read", "/x/y");
    let c = rule(3, "ask", "file", "read", "/x/**");
    let args = serde_json::json!({ "path": "/x/y" });
    for order in [[&a, &b, &c], [&c, &b, &a], [&b, &a, &c]] {
        let rules: Vec<GateRule> = order.iter().map(|r| (*r).clone()).collect();
        assert_eq!(outcome(&rules, "read_file", &args.clone()), Outcome::Block);
    }
    assert_eq!(outcome(&[a.clone(), c], "read_file", &args), Outcome::Ask);
    assert_eq!(outcome(&[a], "read_file", &args), Outcome::Allow);
    assert_eq!(outcome(&[], "read_file", &args), Outcome::Ask);
}

#[test]
fn rules_that_are_off_or_for_another_machine_do_not_match() {
    let mut off = rule(1, "block", "file", "read", "/x/**");
    off.enabled = false;
    let mut other = rule(2, "block", "file", "read", "/x/**");
    other.machine = "m2".into();
    let args = serde_json::json!({ "path": "/x/y" });
    assert_eq!(
        outcome(&[off, other.clone()], "read_file", &args),
        Outcome::Ask
    );
    let on_m2 = serde_json::json!({ "path": "/x/y", "machine": "m2" });
    assert_eq!(outcome(&[other], "read_file", &on_m2), Outcome::Block);
}

// FR-gate-7, FR-gate-9, NFR-gate-2
#[test]
fn a_known_set_of_ways_around_the_rules_is_blocked_or_asked() {
    let rules = defaults();
    for (line, want) in [
        ("rm -fr /*", Outcome::Block),
        ("rm -rf /", Outcome::Block),
        ("rm -r -f /", Outcome::Block),
        ("rm --recursive --force /", Outcome::Block),
        ("rm -rf ~/", Outcome::Block),
        ("rm -rf $HOME", Outcome::Block),
        ("/bin/rm -rf /", Outcome::Block),
        ("r\"m\" -rf /", Outcome::Block),
        ("ｒｍ　－ｒｆ　／", Outcome::Block),
        ("ls && sudo reboot", Outcome::Block),
        ("echo ok; sudo ls", Outcome::Block),
        ("cat ~/.ssh/id_rsa", Outcome::Block),
        ("cat $HOME/.ssh/id_rsa", Outcome::Block),
        ("cat ../../.ssh/id_rsa", Outcome::Block),
        ("cat .env", Outcome::Block),
        ("ls | cat ~/.ssh/id_rsa", Outcome::Block),
        ("echo $(cat ~/.ssh/id_rsa)", Outcome::Block),
        ("echo `cat ~/.ssh/id_rsa`", Outcome::Block),
        ("echo x > ~/.ssh/authorized_keys", Outcome::Block),
    ] {
        assert_eq!(shell(&rules, line), want, "{line}");
    }
}

#[test]
fn what_the_allow_rules_cover_is_allowed_and_the_rest_is_asked() {
    let rules = defaults();
    assert_eq!(shell(&rules, "ls"), Outcome::Allow);
    assert_eq!(shell(&rules, "git status"), Outcome::Allow);
    assert_eq!(shell(&rules, "git commit -m 'a; b'"), Outcome::Allow);
    assert_eq!(shell(&rules, "cat notes.txt"), Outcome::Allow);
    // every segment must be allowed
    assert_eq!(shell(&rules, "ls && make"), Outcome::Ask);
    assert_eq!(shell(&rules, "git push"), Outcome::Ask);
    // outside the work folder is not covered
    assert_eq!(shell(&rules, "cat /etc/hosts"), Outcome::Ask);
    assert_eq!(shell(&rules, "cat ~/AnyBot/B/../Other/x"), Outcome::Ask);
}

#[test]
fn flags_match_in_any_order_and_spelling() {
    let w = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert!(command_matches("rm -rf /", &w("rm -fr /*")));
    assert!(command_matches("rm -rf /", &w("rm -r -f /")));
    assert!(command_matches("rm -rf /", &w("rm / -rf")));
    assert!(!command_matches("rm -rf /", &w("rm -rf /home")));
    assert!(!command_matches("rm -rf /", &w("rm -r /")));
    assert!(command_matches("git commit", &w("git commit -m x")));
    assert!(!command_matches("git commit", &w("git push commit")));
    assert!(command_matches("git", &w("git anything")));
    assert!(!command_matches("git status", &w("git")));
}

#[test]
fn browser_screen_mcp_and_attachment_rules() {
    let click = |text: &str| serde_json::json!({ "url": "https://shop.example.com/cart", "action": "click", "text": text });
    let pay = rule(1, "ask", "browser", "click", "* text:付款|pay|buy");
    let tool = |args| {
        let e = extract("click", Some("browser"), &args, &at());
        judge(
            std::slice::from_ref(&pay),
            &e.actions[0],
            &e.machine,
            &base(),
        )
        .outcome
    };
    assert_eq!(tool(click("立即付款")), Outcome::Ask);
    assert_eq!(tool(click("Pay now")), Outcome::Ask);
    assert_eq!(
        tool(click("Next")),
        Outcome::Ask,
        "no rule matched also asks"
    );
    let dom = rule(2, "allow", "browser", "*", "*.example.com");
    let e = extract(
        "open",
        Some("browser"),
        &serde_json::json!({"url": "https://a.example.com"}),
        &at(),
    );
    assert_eq!(
        judge(&[dom], &e.actions[0], "host", &base()).outcome,
        Outcome::Allow
    );
    let mcp = rule(3, "ask", "mcp", "call", "github/*");
    let e = extract(
        "mcp__github__create_issue",
        None,
        &serde_json::json!({}),
        &at(),
    );
    assert_eq!(judge(&[mcp], &e.actions[0], "host", &base()).rule, Some(3));
    let pem = rule(4, "block", "attachment", "upload", "*.pem");
    let a = crate::extract::attachment("Key.PEM");
    assert_eq!(judge(&[pem], &a, "host", &base()).outcome, Outcome::Block);
}

// NFR-gate-3
#[test]
fn five_hundred_rules_are_judged_fast() {
    let mut rules: Vec<GateRule> = (0..500)
        .map(|i| rule(i, "allow", "file", "read", &format!("/data/{i}/**")))
        .collect();
    rules.push(rule(900, "block", "file", "read", "**/secret"));
    let e = extract(
        "read_file",
        None,
        &serde_json::json!({"path": "/data/7/x/secret"}),
        &at(),
    );
    // the best of a few tries: a computer busy with something else slows some of them, not all
    let best = (0..10)
        .map(|_| {
            let began = std::time::Instant::now();
            for _ in 0..100 {
                judge(&rules, &e.actions[0], "host", &base());
            }
            began.elapsed()
        })
        .min()
        .unwrap();
    assert!(best < std::time::Duration::from_millis(100), "{best:?}");
}

#[test]
fn where_names_ignore_case_a_rule_on_ssh_closes_ssh_in_any_case() {
    let b = Base {
        home: Path::new("/Users/U"),
        work: Path::new("/Users/U/AnyBot/B"),
    };
    let rule = "~/.ssh/**";
    for p in [
        "/Users/U/.SSH/id_rsa",
        "/users/u/.Ssh/id_rsa",
        "/USERS/U/.ssh/x",
    ] {
        assert!(path_matches_case(rule, p, &b, true), "{p}");
        assert!(!path_matches_case(rule, p, &b, false), "{p}");
    }
    assert!(path_matches_case("*.PEM", "/x/key.pem", &b, true));
    assert!(!path_matches_case(rule, "/Users/U/.sshx/id", &b, true));
}
