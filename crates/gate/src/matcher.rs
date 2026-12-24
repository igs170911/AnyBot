//! Matching actions against rules (FR-gate-4, 5): block beats ask beats
//! allow, whatever the order of the rules; nothing matching means ask.

use std::path::Path;

use anybot_store::GateRule;

use super::extract::Action;
use super::path::expand_pattern;
use super::shell::{fold, program};
use anybot_core::{glob_match, name_match, path_text, slashed};

/// What the rules say about one action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Do it.
    Allow,
    /// Ask the user.
    Ask,
    /// Do not.
    Block,
}

impl Outcome {
    /// `allow`, `ask` or `block`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ask => "ask",
            Self::Block => "block",
        }
    }

    fn of(result: &str) -> Self {
        match result {
            "block" => Self::Block,
            "allow" => Self::Allow,
            _ => Self::Ask,
        }
    }

    fn strength(self) -> u8 {
        match self {
            Self::Block => 2,
            Self::Ask => 1,
            Self::Allow => 0,
        }
    }
}

/// The folders the patterns of a rule are written against.
pub struct Base<'a> {
    /// The home folder (`~`).
    pub home: &'a Path,
    /// The work folder (`{workdir}`).
    pub work: &'a Path,
}

/// What the rules decided about one action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The action.
    pub outcome: Outcome,
    /// The rule that decided, if one did.
    pub rule: Option<i64>,
}

/// Decide one action. Rules that are off, or for another machine, are skipped.
pub fn judge(rules: &[GateRule], a: &Action, machine: &str, base: &Base<'_>) -> Judged {
    let mut best: Option<(Outcome, i64)> = None;
    for r in rules {
        if !r.enabled || r.category != a.category || !covers(&r.action, a.action) {
            continue;
        }
        if r.machine != "*" && r.machine != machine {
            continue;
        }
        let out = Outcome::of(&r.result);
        if a.block_only && out != Outcome::Block {
            continue;
        }
        if a.each_time && out == Outcome::Allow {
            continue;
        }
        if best.is_some_and(|(b, _)| b.strength() >= out.strength()) || !target_matches(r, a, base)
        {
            continue;
        }
        best = Some((out, r.id));
    }
    match best {
        Some((outcome, id)) => Judged {
            outcome,
            rule: Some(id),
        },
        // a word that may not be a file, or an MCP tool that only reads, is no reason to ask
        None if a.block_only || a.quiet => Judged {
            outcome: Outcome::Allow,
            rule: None,
        },
        None => Judged {
            outcome: Outcome::Ask,
            rule: None,
        },
    }
}

fn covers(rule_action: &str, action: &str) -> bool {
    rule_action == "*" || rule_action == action
}

fn target_matches(r: &GateRule, a: &Action, base: &Base<'_>) -> bool {
    match a.category {
        "file" => path_matches(&r.target, &a.target, base),
        "attachment" => {
            let name = a.target.as_str();
            if r.target.contains('/') {
                path_matches(&r.target, name, base)
            } else {
                name_match(&r.target.to_lowercase(), &name.to_lowercase())
            }
        }
        // an allow rule for a dangerous command covers its whole line only
        "command" if r.result == "allow" && super::narrow::whole_line_only(&a.words) => {
            super::narrow::same_line(&r.target, &a.words)
        }
        "command" => command_matches(&r.target, &a.words),
        "browser" => browser_matches(&r.target, a),
        "screen" => screen_matches(&r.target, a),
        "bot" => name_match(&r.target.to_lowercase(), &a.target.to_lowercase()),
        _ => glob_match(&r.target, &a.target),
    }
}

/// A pattern without a `/` is about the name only; otherwise the whole path.
/// Where the system ignores case in names (macOS), so does the match:
/// `~/.SSH/id_rsa` is the file a rule on `~/.ssh/**` closes.
fn path_matches(pattern: &str, path: &str, base: &Base<'_>) -> bool {
    path_matches_case(
        pattern,
        path,
        base,
        anybot_tools::paths::CASE_INSENSITIVE_FS,
    )
}

pub(super) fn path_matches_case(pattern: &str, path: &str, base: &Base<'_>, fold: bool) -> bool {
    if fold {
        let h = path_text(base.home).to_lowercase();
        let w = path_text(base.work).to_lowercase();
        let low = Base {
            home: Path::new(&h),
            work: Path::new(&w),
        };
        let (p, t) = (pattern.to_lowercase(), path.to_lowercase());
        return path_matches_case(&p, &t, &low, false);
    }
    let pattern = slashed(pattern);
    if !pattern.contains('/') {
        let name = path.rsplit('/').next().unwrap_or(path);
        return name_match(&pattern, name);
    }
    glob_match(&expand_pattern(&pattern, base.home, base.work), path)
}

/// `domain` or `domain text:word|word`: the words are looked for in the
/// text on the button or field, ignoring case.
fn browser_matches(target: &str, a: &Action) -> bool {
    let (domain, words) = match target.split_once(" text:") {
        Some((d, w)) => (d.trim(), Some(w)),
        None => (target.trim(), None),
    };
    if !name_match(&domain.to_lowercase(), &a.target) {
        return false;
    }
    words.is_none_or(|w| {
        !a.text.is_empty()
            && w.split('|')
                .map(str::to_lowercase)
                .any(|word| !word.is_empty() && a.text.contains(&word))
    })
}

/// `app`, `app text:words` or `app title:words`: the words are looked for in
/// the text on the button or in the window title, ignoring case; both may be given.
fn screen_matches(target: &str, a: &Action) -> bool {
    let mut parts = target.split(" text:");
    let head = parts.next().unwrap_or("");
    let (head, title) = match head.split_once(" title:") {
        Some((h, t)) => (h, Some(t)),
        None => (head, None),
    };
    let (words, title) = match parts.next() {
        Some(w) => match w.split_once(" title:") {
            Some((w, t)) => (Some(w), Some(t)),
            None => (Some(w), title),
        },
        None => (None, title),
    };
    let has = |haystack: &str, list: &str| {
        list.split('|')
            .map(str::to_lowercase)
            .any(|word| !word.is_empty() && haystack.contains(&word))
    };
    name_match(&head.trim().to_lowercase(), &a.target)
        && words.is_none_or(|w| !a.text.is_empty() && has(&a.text, w))
        && title.is_none_or(|t| !a.title.is_empty() && has(&a.title, t))
}

fn is_flag(w: &str) -> bool {
    w.starts_with('-') && w.len() > 1
}

/// A word that names a place, not a sub-command.
fn pathlike(w: &str) -> bool {
    w.starts_with(['/', '~', '.']) || w.contains('/') || w.contains('*')
}

/// `/*`, `/.` and a trailing `/` all mean the folder itself.
fn place(w: &str) -> String {
    let mut s = w.to_owned();
    while s.len() > 1 {
        if let Some(t) = s
            .strip_suffix("/*")
            .or_else(|| s.strip_suffix("/."))
            .or_else(|| s.strip_suffix('/'))
        {
            s = t.to_owned();
        } else {
            break;
        }
    }
    let s = s.replace("//", "/");
    if s.is_empty() { "/".to_owned() } else { s }
}

/// The letters of the short flags in `flags`; `--recursive` and `--force`
/// count as `r` and `f`, other long flags as themselves.
fn flag_set(flags: &[&String]) -> Vec<String> {
    let mut out = Vec::new();
    for f in flags {
        if let Some(long) = f.strip_prefix("--") {
            out.push(match long {
                "recursive" => "r".to_owned(),
                "force" => "f".to_owned(),
                other => format!("--{other}"),
            });
        } else {
            out.extend(
                f.trim_start_matches('-')
                    .chars()
                    .map(|c| c.to_ascii_lowercase().to_string()),
            );
        }
    }
    out
}

/// A rule's command is a prefix: the program, its sub-command words in
/// order, its flags in any order and spelling, and the places it names.
fn command_matches(rule: &str, words: &[String]) -> bool {
    let rule = fold(rule);
    let rw: Vec<&str> = rule.split_whitespace().collect();
    let Some((head, tail)) = rw.split_first() else {
        return false;
    };
    if !name_match(head, program(words)) {
        return false;
    }
    let args = words.get(1..).unwrap_or_default();
    let have_flags = flag_set(&args.iter().filter(|a| is_flag(a)).collect::<Vec<_>>());
    let positional: Vec<&String> = args.iter().filter(|a| !is_flag(a)).collect();
    let mut sub = 0;
    for tok in tail {
        if is_flag(tok) {
            let need = flag_set(&[&(*tok).to_owned()]);
            if !need.iter().all(|n| have_flags.contains(n)) {
                return false;
            }
        } else if pathlike(tok) {
            if !positional.iter().any(|p| place(p) == place(tok)) {
                return false;
            }
        } else {
            if positional.get(sub).map(|p| p.as_str()) != Some(*tok) {
                return false;
            }
            sub += 1;
        }
    }
    true
}

#[cfg(test)]
mod tests;
