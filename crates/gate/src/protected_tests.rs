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

// FR-skill-16, NFR-bot-3
#[test]
fn a_trusted_skills_script_in_the_cache_can_run_but_not_be_changed() {
    let skill = "/h/u/.local/share/anybot/skills-cache/7";
    let trusted = vec![
        rule(60, "allow", "file", "read", &format!("{skill}/**")),
        rule(
            61,
            "allow",
            "command",
            "run",
            &format!("python3 {skill}/scripts/a.py"),
        ),
    ];
    let line = format!("python3 {skill}/scripts/a.py");
    let j = judged_with(
        Mode::Rules,
        trusted.clone(),
        "shell",
        &json!({ "command": line }),
    );
    assert_eq!(j.outcome, Outcome::Allow, "{:?}", j.why);
    for line in [
        format!("echo x > {skill}/scripts/a.py"),
        format!("cat {skill}/../../anybot.db"),
        "cat ~/.local/share/anybot/skills-cache-x/a".to_owned(),
    ] {
        let j = judged_with(
            Mode::AllowAll,
            trusted.clone(),
            "shell",
            &json!({ "command": line }),
        );
        assert_eq!((j.outcome, j.why), (Outcome::Block, Why::OwnData), "{line}");
    }
}

const AGENT_FILES: &[&str] = &[
    ".claude/settings.json",
    ".claude/settings.local.json",
    ".claude/hooks/pre.sh",
    ".mcp.json",
    ".codex/config.toml",
    ".codex/hooks.json",
    ".gemini/settings.json",
    ".cursor/mcp.json",
    ".cursor/hooks.json",
    "opencode.json",
    "opencode.jsonc",
    ".opencode/plugin/x.js",
];

proptest::proptest! {
    // INV-risk-2
    #[test]
    fn a_write_to_an_agents_command_settings_is_closed_in_every_mode(
        prefix in "(/h/u/AnyBot/B|/srv/[a-z]{1,6}|~/[a-z]{1,6})(/[a-z]{1,6}){0,2}/",
        which in 0..AGENT_FILES.len(),
        mode in proptest::sample::select(vec![Mode::AllowAll, Mode::Rules, Mode::AskAll]),
        tool in proptest::sample::select(vec!["edit_file", "shell"]),
    ) {
        let opening = vec![rule(50, "allow", "file", "*", "**"), rule(51, "allow", "command", "run", "*")];
        let path = format!("{prefix}{}", AGENT_FILES[which]);
        let args = if tool == "shell" {
            json!({ "command": format!("echo x > {path}") })
        } else {
            json!({ "path": path })
        };
        let j = judged_with(mode, opening.clone(), tool, &args);
        proptest::prop_assert_eq!((j.outcome, j.why), (Outcome::Block, Why::OwnData), "{}", path);
        let read = judged_with(Mode::AllowAll, opening, "read_file", &json!({ "path": path }));
        proptest::prop_assert_eq!(read.outcome, Outcome::Allow, "{}", path);
    }

    // INV-risk-2
    #[test]
    fn files_next_to_them_are_not_closed(
        prefix in "(/h/u/AnyBot/B|/srv/[a-z]{1,6})(/[a-z]{1,6}){0,2}/",
        name in proptest::sample::select(vec![
            ".claude/notes.md", "CLAUDE.md", "AGENTS.md", "GEMINI.md", ".mcp.json.bak",
            ".cursor/rules/a.mdc", ".claude/settings.json.bak", "my-opencode.json", ".codex/notes.md",
        ]),
    ) {
        let opening = vec![rule(50, "allow", "file", "*", "**")];
        let j = judged_with(Mode::AllowAll, opening, "edit_file", &json!({ "path": format!("{prefix}{name}") }));
        proptest::prop_assert_eq!(j.outcome, Outcome::Allow);
    }
}
