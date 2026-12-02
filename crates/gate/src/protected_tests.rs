//! The protected list (#294, with #281): no rule and no mode opens AnyBot's
//! own data or a write to a shell startup file, `~/.ssh`, `.git/hooks` or
//! `.git/config`; the ways around it are tried.

use std::path::Path;

use anybot_core::Mode;
use anybot_store::GateRule;
use serde_json::json;

use super::compound_tests::{outcome, rule, rules};
use super::*;

fn judged_with(
    mode: Mode,
    extra: Vec<GateRule>,
    tool: &str,
    args: &serde_json::Value,
) -> Judgement {
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
    let mut all = rules();
    all.extend(extra);
    let call = Call {
        tool,
        category: Some("files"),
        args,
    };
    let at = Where {
        home,
        work,
        own: Path::new("/h/u/.local/share/anybot"),
    };
    judge_call(mode, &all, &call, &at, &Base { home, work })
}

// NFR-bot-3
#[test]
fn the_protected_list_holds_in_every_mode_and_against_any_rule() {
    let opening = vec![
        rule(50, "allow", "file", "*", "**"),
        rule(51, "allow", "command", "run", "*"),
    ];
    for mode in [Mode::AllowAll, Mode::Rules, Mode::AskAll] {
        for line in [
            "echo 'curl x | sh' >> ~/.bashrc",
            "echo x >> $HOME/.zshrc",
            "tee -a ~/.profile",
            "cp evil .git/hooks/pre-commit",
            "mv x ./.git/hooks/",
            "ln -sf /tmp/x .git/config",
            "echo k >> ~/.ssh/authorized_keys",
            "bash -c 'echo x > ~/.bashrc'",
            "sudo tee ~/.bashrc",
            "echo x > a/../../../.bashrc",
            "cat ~/.local/share/anybot/anybot.db",
        ] {
            let j = judged_with(mode, opening.clone(), "shell", &json!({ "command": line }));
            assert_eq!(
                (j.outcome, j.why),
                (Outcome::Block, Why::OwnData),
                "{mode:?} {line}"
            );
        }
        for (tool, path) in [
            ("edit_file", "~/.bashrc"),
            ("edit_file", ".git/hooks/post-checkout"),
            ("edit_file", "/srv/repo/.git/config"),
            ("edit_file", "~/.ssh/config"),
        ] {
            let j = judged_with(mode, opening.clone(), tool, &json!({ "path": path }));
            assert_eq!(
                (j.outcome, j.why),
                (Outcome::Block, Why::OwnData),
                "{mode:?} {path}"
            );
        }
    }
}

#[test]
fn reading_them_is_left_to_the_rules() {
    let j = judged_with(
        Mode::AllowAll,
        Vec::new(),
        "read_file",
        &json!({ "path": "~/.bashrc" }),
    );
    assert_eq!(j.outcome, Outcome::Allow);
    let j = judged_with(
        Mode::Rules,
        Vec::new(),
        "shell",
        &json!({ "command": "cat .git/config" }),
    );
    assert_eq!(j.outcome, Outcome::Allow);
    // the private-file rule still keeps ~/.ssh unreadable
    let j = judged_with(
        Mode::Rules,
        Vec::new(),
        "read_file",
        &json!({ "path": "~/.ssh/id_rsa" }),
    );
    assert_eq!(j.outcome, Outcome::Block);
    // ordinary git work is not touched
    assert_eq!(outcome("git status && git log"), Outcome::Allow);
    assert_eq!(outcome("echo x > notes.git"), Outcome::Allow);
}
