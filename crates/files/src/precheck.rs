//! Common mistakes refused before a command runs (#291): a trailing `&`
//! (the command would run on with nobody reading its output), and `kill`,
//! `pkill` or `killall` that would end AnyBot itself.

use super::words;

/// What a command would have to name to hit AnyBot.
pub(super) struct Me {
    /// AnyBot's process id.
    pub pid: u32,
    /// Its process group.
    pub pgid: u32,
    /// Its names: the process name and the program's file name, lower case.
    pub names: Vec<String>,
    /// Its whole command line, lower case.
    pub cmdline: String,
}

impl Me {
    /// This process.
    pub fn current() -> Self {
        let pid = std::process::id();
        let pgid = nix::unistd::getpgrp().as_raw().unsigned_abs();
        let mut names = vec!["anybot".to_owned()];
        if let Ok(comm) = std::fs::read_to_string("/proc/self/comm") {
            names.push(comm.trim().to_lowercase());
        }
        if let Some(n) = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        {
            names.push(n);
        }
        let cmdline = std::fs::read("/proc/self/cmdline")
            .map(|b| {
                String::from_utf8_lossy(&b)
                    .replace('\0', " ")
                    .to_lowercase()
            })
            .unwrap_or_else(|_| names.join(" "));
        Self {
            pid,
            pgid,
            names,
            cmdline,
        }
    }
}

/// Why `command` is refused, for the model; `None` when it may run.
pub(super) fn refuse(command: &str, me: &Me) -> Option<String> {
    let t = command.trim_end();
    if t.ends_with('&') && !t.ends_with("&&") && !t.ends_with("\\&") && !t.ends_with(">&") {
        return Some(words::TRAILING_AMPERSAND.to_owned());
    }
    for seg in segments(command) {
        let words: Vec<String> = seg
            .split_whitespace()
            .map(|w| w.trim_matches(['\'', '"']).to_owned())
            .collect();
        let Some(prog) = words.first().map(|w| w.rsplit('/').next().unwrap_or(w)) else {
            continue;
        };
        let args = &words[1..];
        let hit = match prog {
            "kill" => kill_hits(args, me),
            "pkill" => pattern_hits(args, me, false),
            "killall" => pattern_hits(args, me, true),
            _ => None,
        };
        if let Some(what) = hit {
            return Some(words::kills_anybot(&what));
        }
    }
    None
}

/// The simple commands of a line, roughly: split at `;`, `&`, `|` and new lines.
fn segments(line: &str) -> impl Iterator<Item = &str> {
    line.split(['\n', ';', '&', '|', '(', ')', '`'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// What of `kill <args>` names AnyBot.
fn kill_hits(args: &[String], me: &Me) -> Option<String> {
    let mut rest = args;
    match rest.first().map(String::as_str) {
        Some("-l" | "-L") => return None,
        Some("-s" | "-n") => rest = rest.get(2..).unwrap_or_default(),
        Some(w) if w.starts_with('-') && w != "--" => rest = &rest[1..],
        _ => {}
    }
    if rest.first().is_some_and(|w| w == "--") {
        rest = &rest[1..];
    }
    let mine = [
        "-1".to_owned(),
        me.pid.to_string(),
        format!("-{}", me.pgid),
        "$ppid".to_owned(),
        "${ppid}".to_owned(),
    ];
    rest.iter()
        .find(|t| mine.contains(&t.to_lowercase()))
        .map(|t| format!("kill {t}"))
}

/// What of `pkill <args>` (or `killall`, `exact`) matches AnyBot's name.
fn pattern_hits(args: &[String], me: &Me, exact: bool) -> Option<String> {
    let full = args.iter().any(|a| a == "-f" || a == "--full");
    let pattern = args.iter().rev().find(|a| !a.starts_with('-'))?;
    let p = pattern.to_lowercase();
    let p = p.trim_start_matches('^').trim_end_matches('$');
    if p.is_empty() {
        return None;
    }
    let hits = if exact {
        me.names.iter().any(|n| n == p)
    } else if full {
        me.cmdline.contains(p)
    } else {
        me.names.iter().any(|n| n.contains(p))
    };
    hits.then(|| pattern.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me() -> Me {
        Me {
            pid: 4242,
            pgid: 4200,
            names: vec!["anybot".into()],
            cmdline: "/usr/bin/anybot --data /home/u/.local/share/anybot".into(),
        }
    }

    fn refused(c: &str) -> bool {
        refuse(c, &me()).is_some()
    }

    #[test]
    fn a_trailing_ampersand_is_refused_and_says_what_to_do() {
        for c in ["sleep 100 &", "npm run dev &  ", "a && b &"] {
            let why = refuse(c, &me()).unwrap();
            assert!(why.contains("timeout"), "{c}: {why}");
        }
        for c in ["a && b", "echo 'x' 2>&1", "ls", "echo a \\&"] {
            assert!(!refused(c), "{c}");
        }
    }

    #[test]
    fn kill_aimed_at_anybot_is_refused() {
        for c in [
            "kill 4242",
            "kill -9 4242",
            "kill -s KILL 4242",
            "kill -9 -1",
            "kill -- -4200",
            "kill $PPID",
            "ls; kill -TERM 4242",
            "pkill anybot",
            "pkill -f 'share/anybot'",
            "pkill -9 any",
            "killall anybot",
            "/usr/bin/pkill ^anybot$",
        ] {
            assert!(refused(c), "{c}");
        }
    }

    #[test]
    fn kill_aimed_elsewhere_runs() {
        for c in [
            "kill 1234",
            "kill -9 1234 && echo ok",
            "kill -l",
            "pkill node",
            "pkill -f 'python server.py'",
            "killall any",
            "kill %1",
        ] {
            assert!(!refused(c), "{c}");
        }
    }
}
