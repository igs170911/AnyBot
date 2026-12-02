//! Looking inside what a simple command runs (#294): `FOO=bar`, `env`,
//! `time`, `timeout` and the like are peeled off; `sudo` and `doas` stay
//! (a rule on `sudo` still sees them) and what they run is judged too;
//! `bash -c '…'` is judged by the commands in its text. What cannot be seen
//! (`eval`, `bash script.sh`, `python -c`, `xargs`) is reported, and asked.

use super::{Segment, flags, parse_at};

/// How deep `bash -c` inside `bash -c` is followed before it counts as unreadable.
pub(super) const MAX_DEPTH: usize = 4;

/// Programs that run text they are given, so what they run cannot be seen.
const OPAQUE: &[&str] = &[
    "eval", "exec", "source", ".", "xargs", "watch", "bash", "sh", "zsh", "dash", "ksh", "fish",
    "csh", "tcsh",
];

/// Shells whose `-c` text is a command line that can be taken apart.
const SHELLS: &[&str] = &["bash", "sh", "zsh", "dash", "ksh"];

/// Programs that run code given with one of these flags.
const INLINE: &[(&str, &[&str])] = &[
    ("python", &["-c"]),
    ("python3", &["-c"]),
    ("node", &["-e", "--eval", "-p"]),
    ("perl", &["-e", "-E"]),
    ("ruby", &["-e"]),
    ("php", &["-r"]),
    ("lua", &["-e"]),
    ("find", &["-exec", "-execdir", "-ok", "-okdir", "-delete"]),
];

/// Wrappers that only run what follows them, with their options that take a value.
const WRAPPERS: &[(&str, &[&str])] = &[
    ("time", &["-f", "--format", "-o", "--output"]),
    ("nohup", &[]),
    ("command", &[]),
    ("builtin", &[]),
    ("nice", &["-n", "--adjustment"]),
    ("env", &["-u", "--unset", "-C", "--chdir"]),
    ("stdbuf", &["-i", "-o", "-e"]),
    ("timeout", &["-s", "--signal", "-k", "--kill-after"]),
    ("ionice", &["-c", "-n", "-p"]),
    ("setsid", &[]),
];

/// Programs that run what follows them as someone else: kept, and what they run judged too.
const PRIVILEGED: &[(&str, &[&str])] = &[
    (
        "sudo",
        &[
            "-u", "-g", "-h", "-p", "-C", "-D", "-R", "-T", "-r", "-t", "-U",
        ],
    ),
    ("doas", &["-u", "-C"]),
];

/// Variables that change what a program loads or runs.
const RISKY_ENV: &[&str] = &[
    "PATH",
    "BASH_ENV",
    "ENV",
    "PROMPT_COMMAND",
    "IFS",
    "SHELLOPTS",
    "BASHOPTS",
    "PS4",
    "PAGER",
    "EDITOR",
    "VISUAL",
    "PYTHONPATH",
    "PYTHONSTARTUP",
    "PYTHONHOME",
    "NODE_OPTIONS",
    "NODE_PATH",
    "PERL5OPT",
    "PERL5LIB",
    "RUBYOPT",
    "RUBYLIB",
    "SSH_ASKPASS",
];
const RISKY_ENV_PREFIX: &[&str] = &[
    "LD_",
    "DYLD_",
    "GIT_CONFIG",
    "GIT_SSH",
    "GIT_EXEC_PATH",
    "GIT_ASKPASS",
    "GIT_PAGER",
    "GIT_EDITOR",
    "GIT_EXTERNAL_DIFF",
    "GIT_PROXY_COMMAND",
    "GIT_TEMPLATE_DIR",
];

/// Programs that set variables for what runs after them.
const SETTERS: &[&str] = &["export", "declare", "typeset", "readonly", "local"];

pub(super) fn is_assignment(w: &str) -> bool {
    let Some((name, _)) = w.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether `w` sets a variable that changes what a program loads or runs.
fn risky_assignment(w: &str) -> bool {
    let Some((name, _)) = w.split_once('=').filter(|_| is_assignment(w)) else {
        return false;
    };
    let name = name.to_uppercase();
    RISKY_ENV.contains(&name.as_str()) || RISKY_ENV_PREFIX.iter().any(|p| name.starts_with(p))
}

/// The program's name without its folder: `/bin/rm` is `rm`.
pub(crate) fn program(words: &[String]) -> &str {
    let w = words.first().map_or("", String::as_str);
    w.rsplit('/').next().unwrap_or(w)
}

/// How many words of `args` are options (with their values, from `takes`).
fn options(args: &[String], takes: &[&str]) -> usize {
    let mut i = 0;
    while let Some(w) = args.get(i) {
        if w == "--" {
            return i + 1;
        }
        if !w.starts_with('-') || w == "-" {
            break;
        }
        i += 1 + usize::from(takes.contains(&w.as_str()));
    }
    i.min(args.len())
}

/// Drop `FOO=bar` in front and wrappers like `time` and `env`; a risky
/// variable is reported. A wrapper with nothing after it (`env` alone, which
/// prints every variable) stays as it is.
fn strip(mut seg: Segment, why: &mut Option<&'static str>) -> Segment {
    let original = seg.words.clone();
    loop {
        let skip = match seg.words.first() {
            Some(w) if is_assignment(w) => {
                if risky_assignment(w) {
                    why.get_or_insert("env");
                }
                1
            }
            Some(_) => {
                let prog = program(&seg.words).to_owned();
                let Some((_, takes)) = WRAPPERS.iter().find(|(p, _)| *p == prog) else {
                    break;
                };
                let rest = &seg.words[1..];
                if prog == "env" && rest.iter().any(|w| w == "-S" || w.starts_with("--split")) {
                    why.get_or_insert("shell");
                }
                let mut n = 1 + options(rest, takes);
                // the time limit of `timeout`
                n += usize::from(prog == "timeout" && seg.words.len() > n);
                n
            }
            None => break,
        };
        seg.words.drain(..skip.min(seg.words.len()));
    }
    if seg.words.is_empty() {
        seg.words = original;
    }
    seg
}

/// The text `bash -c` runs, if the shell is given one.
fn script_of(words: &[String]) -> Option<&String> {
    let mut has_c = false;
    let mut i = 1;
    while let Some(w) = words.get(i) {
        if w.starts_with("--") {
            i += 1;
        } else if w == "-o" || w == "+o" {
            i += 2;
        } else if w.starts_with(['-', '+']) && w.len() > 1 {
            has_c |= w.starts_with('-') && w.contains('c');
            i += 1;
        } else {
            return has_c.then_some(w);
        }
    }
    None
}

/// Why a segment runs something that cannot be seen, if it does.
fn opaque(seg: &Segment) -> Option<&'static str> {
    let prog = program(&seg.words);
    let args = seg.words.get(1..).unwrap_or_default();
    if OPAQUE.contains(&prog) {
        return Some("shell");
    }
    if SETTERS.contains(&prog) && args.iter().any(|a| risky_assignment(a)) {
        return Some("env");
    }
    let flags = INLINE.iter().find(|(p, _)| *p == prog).map(|(_, f)| *f)?;
    args.iter()
        .any(|a| flags.contains(&a.as_str()))
        .then_some("inline")
}

/// The commands `seg` really runs, and why some cannot be seen, if so.
pub(super) fn expand(seg: Segment, depth: usize) -> (Vec<Segment>, Option<&'static str>) {
    let mut why = None;
    let seg = strip(seg, &mut why);
    let prog = program(&seg.words).to_owned();
    if let Some((_, takes)) = PRIVILEGED.iter().find(|(p, _)| *p == prog) {
        let rest = &seg.words[1..];
        let inner = rest[options(rest, takes)..].to_vec();
        let mut out = vec![seg.clone()];
        if !inner.is_empty() {
            let (more, w) = expand(
                Segment {
                    words: inner,
                    writes: Vec::new(),
                    piped: seg.piped,
                },
                depth + 1,
            );
            out.extend(more);
            why = why.or(w);
        }
        return (out, why);
    }
    if SHELLS.contains(&prog.as_str())
        && let Some(script) = script_of(&seg.words)
    {
        if depth >= MAX_DEPTH {
            return (vec![seg], Some("shell"));
        }
        let inner = parse_at(script, depth + 1);
        let mut out = inner.segments;
        if !seg.writes.is_empty() {
            out.push(Segment {
                words: Vec::new(),
                writes: seg.writes,
                piped: false,
            });
        }
        return (out, why.or(inner.unreadable));
    }
    let args = seg.words.get(1..).unwrap_or_default();
    let w = opaque(&seg).or_else(|| flags::risky(&prog, args).then_some("flag"));
    (vec![seg], why.or(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_text_of_a_shell_is_found_after_its_options() {
        let s = |p: &[&str]| script_of(&w(p)).cloned();
        assert_eq!(s(&["bash", "-c", "ls"]), Some("ls".into()));
        assert_eq!(s(&["bash", "-lec", "ls"]), Some("ls".into()));
        assert_eq!(s(&["sh", "-o", "pipefail", "-c", "ls"]), Some("ls".into()));
        assert_eq!(s(&["bash", "--norc", "-c", "ls"]), Some("ls".into()));
        assert_eq!(s(&["bash", "run.sh"]), None);
        assert_eq!(s(&["bash", "-c"]), None);
    }

    #[test]
    fn options_count_their_values() {
        assert_eq!(options(&w(&["-n", "5", "rm"]), &["-n"]), 2);
        assert_eq!(options(&w(&["-i", "rm"]), &[]), 1);
        assert_eq!(options(&w(&["--", "-rm"]), &[]), 1);
        assert_eq!(options(&w(&["-u"]), &["-u"]), 1);
    }
}
