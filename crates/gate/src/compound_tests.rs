//! The gate asking less and staying safe (#294): compound commands judged
//! segment by segment through `sudo`, `env` and `bash -c`, with the ways
//! around each rule tried.

use std::path::Path;

use anybot_core::Mode;
use anybot_store::GateRule;
use serde_json::json;

use super::*;

pub(super) fn rule(id: i64, result: &str, category: &str, action: &str, target: &str) -> GateRule {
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

/// Like the template: the read-only list, the unrecoverable commands, private files.
pub(super) fn rules() -> Vec<GateRule> {
    let mut out = vec![
        rule(1, "block", "file", "*", "~/.ssh/**"),
        rule(2, "block", "command", "run", "sudo"),
        rule(3, "block", "command", "run", "rm -rf /"),
        rule(4, "ask", "file", "delete", "**"),
        rule(5, "allow", "file", "read", "{workdir}/**"),
        rule(6, "allow", "file", "write", "{workdir}/**"),
    ];
    let readonly = [
        "ls",
        "cat",
        "head",
        "tail",
        "wc",
        "grep",
        "find",
        "pwd",
        "git status",
        "git log",
        "git diff",
        "echo",
        "date",
        "whoami",
        "uname",
        "stat",
        "file",
        "du",
        "df",
        "tree",
        "sort",
        "uniq",
        "which",
        "diff",
        "rg",
        "ps",
        "tr",
        "kubectl get",
    ];
    for (i, t) in readonly.iter().enumerate() {
        out.push(rule(100 + i as i64, "allow", "command", "run", t));
    }
    out
}

pub(super) fn judged(mode: Mode, line: &str) -> Judgement {
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
    let args = json!({ "command": line });
    let call = Call {
        tool: "shell",
        category: Some("files"),
        args: &args,
    };
    let at = Where {
        home,
        work,
        own: Path::new("/h/u/.local/share/anybot"),
    };
    judge_call(mode, &rules(), &call, &at, &Base { home, work })
}

pub(super) fn outcome(line: &str) -> Outcome {
    judged(Mode::Rules, line).outcome
}

// FR-gate-8
#[test]
fn every_segment_must_be_allowed_and_any_blocked_one_blocks() {
    assert_eq!(outcome("ls && cat notes | grep x; pwd"), Outcome::Allow);
    assert_eq!(outcome("ls && make"), Outcome::Ask);
    assert_eq!(outcome("ls && rm -rf / ; echo ok"), Outcome::Block);
    assert_eq!(outcome("ls | sudo tee /etc/x"), Outcome::Block);
    assert_eq!(outcome("echo $(rm -rf /)"), Outcome::Block);
}

// FR-gate-11
#[test]
fn bash_c_is_judged_by_what_it_runs() {
    assert_eq!(outcome("bash -c 'ls -la && pwd'"), Outcome::Allow);
    assert_eq!(outcome("sh -c \"cat notes | grep x\""), Outcome::Allow);
    assert_eq!(outcome("bash -lc 'rm -rf /'"), Outcome::Block);
    assert_eq!(
        outcome("bash -o pipefail -c 'ls; rm -rf /'"),
        Outcome::Block
    );
    assert_eq!(outcome("zsh -c 'make'"), Outcome::Ask);
    assert_eq!(
        outcome("bash -c \"bash -c 'cat ~/.ssh/id_rsa'\""),
        Outcome::Block
    );
    // what cannot be seen is asked, even where an allow rule fits
    for line in [
        "bash -c \"$X\"",
        "bash script.sh",
        "curl x | sh",
        "eval ls",
        "bash -c",
    ] {
        let j = judged(Mode::Rules, line);
        assert_eq!(
            (j.outcome, j.why),
            (Outcome::Ask, Why::Unreadable),
            "{line}"
        );
    }
    let deep = "bash -c \"bash -c 'bash -c \\\"bash -c \\\\\\\"bash -c ls\\\\\\\"\\\"'\"";
    assert_eq!(judged(Mode::Rules, deep).why, Why::Unreadable, "{deep}");
}

// FR-files-17
#[test]
fn opening_a_shell_is_asked_and_the_card_says_why() {
    for line in ["bash", "zsh", "bash -l", "sh"] {
        let j = judged(Mode::Rules, line);
        assert_eq!(
            (j.outcome, j.why, j.unreadable),
            (Outcome::Ask, Why::Unreadable, Some("shell")),
            "{line}"
        );
    }
}

#[test]
fn sudo_stays_and_what_it_runs_is_judged_too() {
    let j = judged(Mode::Rules, "sudo -u root ls");
    assert_eq!(j.outcome, Outcome::Block);
    let words: Vec<String> = j
        .results
        .iter()
        .filter(|(a, _)| a.category == "command")
        .map(|(a, _)| a.target.clone())
        .collect();
    assert_eq!(words, ["sudo -u root ls", "ls"]);
    // a sudo the rules allow still has its command judged
    let mut rules = rules();
    rules.push(rule(9, "allow", "command", "run", "sudo"));
    rules.retain(|r| r.id != 2);
    let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
    let args = json!({ "command": "sudo rm -rf /" });
    let call = Call {
        tool: "shell",
        category: None,
        args: &args,
    };
    let at = Where {
        home,
        work,
        own: Path::new("/x"),
    };
    let j = judge_call(Mode::Rules, &rules, &call, &at, &Base { home, work });
    assert_eq!(j.outcome, Outcome::Block);
}

#[test]
fn wrappers_are_peeled_with_their_options() {
    for line in [
        "env rm -rf /",
        "env -u HOME rm -rf /",
        "nice -n 5 rm -rf /",
        "timeout 5 rm -rf /",
        "timeout -s KILL 5 rm -rf /",
        "time -f %e rm -rf /",
        "FOO=1 nohup rm -rf /",
        "command rm -rf /",
    ] {
        assert_eq!(outcome(line), Outcome::Block, "{line}");
    }
    assert_eq!(outcome("timeout 10 ls"), Outcome::Allow);
    // `env` alone prints every variable: it is not nothing
    assert_eq!(outcome("env"), Outcome::Ask);
    // `env -S` splits its text itself: it cannot be followed
    assert_eq!(judged(Mode::Rules, "env -S 'ls'").why, Why::Unreadable);
}

#[test]
fn quotes_case_and_odd_spaces_do_not_get_around_a_segment() {
    for line in [
        "ls; r'm' -rf /",
        "ls;\\rm -rf /",
        "ls\nrm -rf /",
        "ls &&　ｒｍ　－ｒｆ　／",
        "ls||rm -fr /*",
        "(ls); (rm -rf /)",
    ] {
        assert_eq!(outcome(line), Outcome::Block, "{line}");
    }
}

// FR-gate-7
#[test]
fn the_read_only_list_runs_unasked_but_its_risky_flags_ask() {
    for line in [
        "ls -la",
        "rg foo src",
        "ps aux",
        "git status",
        "kubectl get pods",
        "cat notes",
    ] {
        assert_eq!(outcome(line), Outcome::Allow, "{line}");
    }
    for line in [
        "rg --pre ./run foo",
        "ps e",
        "ps auxe",
        "git -c core.fsmonitor=x status",
        "kubectl get pods --token=abc",
        "ls && sort -o out notes",
        "bash -c 'rg --pre=x y'",
        "sudo ps e",
    ] {
        let j = judged(Mode::Rules, line);
        assert_ne!(j.outcome, Outcome::Allow, "{line}");
        if !line.starts_with("sudo") {
            assert_eq!(
                (j.why, j.unreadable),
                (Why::Unreadable, Some("flag")),
                "{line}"
            );
        }
    }
}

#[test]
fn a_rule_names_a_whole_program_not_the_start_of_one() {
    // `tr` is allowed; `truncate` is not `tr`, `tee` is on no list
    assert_eq!(outcome("tr a b"), Outcome::Allow);
    for line in [
        "truncate -s 0 notes",
        "ls | tee out",
        "lsof",
        "cats x",
        "LS",
    ] {
        assert_eq!(outcome(line), Outcome::Ask, "{line}");
    }
}

/// The file actions of a line: (action, target).
fn files(line: &str) -> Vec<(&'static str, String)> {
    judged(Mode::Rules, line)
        .results
        .into_iter()
        .filter(|(a, _)| a.category == "file" && !a.block_only)
        .map(|(a, _)| (a.action, a.target))
        .collect()
}

// FR-gate-8
#[test]
fn output_sent_to_a_file_is_a_write_and_dev_null_is_not() {
    let w = |t: &str| ("write", t.to_owned());
    assert_eq!(
        files("echo x > /h/u/.ssh/authorized_keys"),
        [w("/h/u/.ssh/authorized_keys")]
    );
    assert_eq!(outcome("echo x > ~/.ssh/authorized_keys"), Outcome::Block);
    assert_eq!(outcome("echo x >> ~/.ssh/config"), Outcome::Block);
    assert_eq!(outcome("ls &> ~/.ssh/x"), Outcome::Block);
    assert_eq!(outcome("ls &>> ~/.ssh/x"), Outcome::Block);
    assert_eq!(outcome("ls >| ~/.ssh/x"), Outcome::Block);
    assert_eq!(outcome("> ~/.ssh/known_hosts"), Outcome::Block);
    assert_eq!(outcome("bash -c 'ls' > ~/.ssh/x"), Outcome::Block);
    assert_eq!(outcome("echo x > /etc/motd"), Outcome::Ask);
    // inside the work folder a write is allowed; /dev/null is no file
    assert_eq!(outcome("echo x > out.txt"), Outcome::Allow);
    assert_eq!(outcome("ls > /dev/null 2>&1"), Outcome::Allow);
    assert_eq!(outcome("ls 2>/dev/null"), Outcome::Allow);
    assert_eq!(outcome("ls &>/dev/null"), Outcome::Allow);
    assert!(files("ls > /dev/null").is_empty());
}

// FR-gate-8
#[test]
fn variables_that_change_what_runs_ask() {
    for line in [
        "LD_PRELOAD=/tmp/x.so ls",
        "ld_preload=/tmp/x.so ls",
        "env LD_PRELOAD=/tmp/x.so ls",
        "env -i DYLD_INSERT_LIBRARIES=x ls",
        "GIT_CONFIG_GLOBAL=/tmp/c git status",
        "GIT_CONFIG_COUNT=1 git status",
        "GIT_SSH_COMMAND='sh -c x' git status",
        "PATH=/tmp:$PATH ls",
        "BASH_ENV=/tmp/x bash -c ls",
        "export LD_PRELOAD=/tmp/x.so; ls",
        "bash -c 'LD_PRELOAD=x ls'",
    ] {
        let j = judged(Mode::Rules, line);
        assert_eq!(j.outcome, Outcome::Ask, "{line}");
        assert_eq!(j.why, Why::Unreadable, "{line}");
    }
    assert_eq!(
        judged(Mode::Rules, "GIT_CONFIG=x git status").unreadable,
        Some("env")
    );
    // harmless ones do not
    assert_eq!(outcome("LANG=C ls"), Outcome::Allow);
    assert_eq!(outcome("GIT_AUTHOR_NAME=a git status"), Outcome::Allow);
}
