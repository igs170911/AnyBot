//! 「Always allow」 kept narrow (#294): for commands that delete, change
//! permissions, end processes, push, run code or act as someone else, an
//! allow rule covers that whole command line only, never every command that
//! starts like it; and the card offers 「always allow」 only where the rule it
//! would save stops the next card.

use anybot_core::name_match;

use super::draft::draft_of;
use super::judge::{Judgement, Why};
use super::matcher::Outcome;
use super::shell::{fold, program};

/// Programs whose allow rule covers one whole command line.
const WHOLE_LINE: &[&str] = &[
    "rm",
    "rmdir",
    "unlink",
    "shred",
    "chmod",
    "chown",
    "chgrp",
    "chattr",
    "kill",
    "pkill",
    "killall",
    "sudo",
    "doas",
    "su",
    "node",
    "deno",
    "bun",
    "perl",
    "ruby",
    "php",
    "lua",
    "bash",
    "sh",
    "zsh",
    "dash",
    "ksh",
    "fish",
    "sed",
    "awk",
    "gawk",
    "dd",
    "truncate",
    "mv",
    "crontab",
    "systemctl",
    "launchctl",
    "docker",
    "ssh",
    "scp",
    "rsync",
    "curl",
    "wget",
];
/// `git` sub-commands that cannot be taken back.
const GIT_WHOLE_LINE: &[&str] = &["push", "reset", "clean", "rebase", "filter-branch"];

/// Whether an allow rule for `words` must name the whole line.
pub fn whole_line_only(words: &[String]) -> bool {
    let prog = program(words);
    if prog.starts_with("python") || prog.starts_with("mkfs") || WHOLE_LINE.contains(&prog) {
        return true;
    }
    prog == "git"
        && words
            .iter()
            .skip(1)
            .find(|w| !w.starts_with('-'))
            .is_some_and(|sub| GIT_WHOLE_LINE.contains(&sub.as_str()))
}

/// The whole line as a rule's target, if a rule can say it (no word with a
/// space in it, none worked out while running).
pub fn whole_line(words: &[String]) -> Option<String> {
    let plain =
        |w: &String| !w.is_empty() && !w.contains(char::is_whitespace) && !w.contains('\u{1}');
    words.iter().all(plain).then(|| words.join(" "))
}

/// Whether the rule `rule` names exactly the command `words`.
pub fn same_line(rule: &str, words: &[String]) -> bool {
    let rule = fold(rule);
    let tokens: Vec<&str> = rule.split_whitespace().collect();
    let Some((head, tail)) = tokens.split_first() else {
        return false;
    };
    tokens.len() == words.len()
        && name_match(head, program(words))
        && tail.iter().zip(&words[1..]).all(|(t, w)| t == w)
}

/// Whether saving the card's drafts as allow rules would stop the same call
/// from being asked again. Not when the mode or the machine asks anyway, the
/// command cannot be followed, an 「ask」 rule decided (ask beats allow), or
/// something asked about cannot be written as a rule.
pub fn always_allow_helps(j: &Judgement) -> bool {
    if matches!(
        j.why,
        Why::Unreadable | Why::AskAll | Why::NoSandbox | Why::Error
    ) {
        return false;
    }
    j.results
        .iter()
        .filter(|(_, v)| v.outcome != Outcome::Allow)
        .all(|(a, v)| v.rule.is_none() && draft_of(a).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn dangerous_verbs_and_interpreters_need_the_whole_line() {
        for line in [
            "rm -rf build",
            "chmod 777 x",
            "kill 12",
            "git push origin main",
            "python3 x.py",
            "python3.12 -m http.server",
            "sudo ls",
            "sed -i s/a/b/ f",
            "/bin/rm x",
            "mkfs.ext4 /dev/sda",
        ] {
            assert!(whole_line_only(&w(line)), "{line}");
        }
        for line in [
            "git status",
            "git commit -m x",
            "ls -la",
            "make test",
            "cargo build",
        ] {
            assert!(!whole_line_only(&w(line)), "{line}");
        }
    }

    #[test]
    fn a_whole_line_rule_matches_that_line_only() {
        assert!(same_line("rm -rf build", &w("rm -rf build")));
        assert!(same_line("rm -rf build", &w("/bin/rm -rf build")));
        assert!(!same_line("rm -rf build", &w("rm -rf build /")));
        assert!(!same_line("rm build", &w("rm -rf build")));
        assert!(!same_line("rm", &w("rm -rf /")));
        assert!(!same_line("", &w("rm")));
    }

    #[test]
    fn a_line_with_a_spaced_word_cannot_be_a_rule() {
        assert_eq!(whole_line(&w("rm -rf build")), Some("rm -rf build".into()));
        let spaced = vec!["git".into(), "push".into(), "a b".into()];
        assert_eq!(whole_line(&spaced), None);
        assert_eq!(whole_line(&["rm".into(), "\u{1}".into()]), None);
    }
}
