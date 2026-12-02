//! Flags that make a program on the read-only list do more than read (#294):
//! run another program (`rg --pre`, `git -c`), print secrets (`ps e`,
//! `kubectl --token`) or write a file (`sort -o`). A command with one is
//! asked, even where a rule allows the program.

/// Each program and its flags that are not read-only.
const RISKY: &[(&str, &[&str])] = &[
    ("rg", &["--pre"]),
    (
        "git",
        &[
            "-c",
            "--config-env",
            "--exec-path",
            "--ext-diff",
            "--output",
            "--upload-pack",
            "--receive-pack",
        ],
    ),
    ("kubectl", &["--token", "--password"]),
    ("find", &["-fprint", "-fprint0", "-fprintf", "-fls"]),
    ("sort", &["-o", "--output", "--compress-program"]),
    ("tree", &["-o"]),
    ("date", &["-s", "--set"]),
    ("file", &["-C", "--compile"]),
];

/// Whether `arg` is `flag`, or `--flag=value`.
fn is(arg: &str, flag: &str) -> bool {
    arg == flag
        || (flag.starts_with("--")
            && arg
                .strip_prefix(flag)
                .is_some_and(|rest| rest.starts_with('=')))
}

/// `ps` in the BSD style (`ps e`, `ps auxe`) prints every process's environment.
fn ps_environment(args: &[String]) -> bool {
    args.iter().any(|a| {
        !a.starts_with('-') && a.chars().all(|c| c.is_ascii_alphabetic()) && a.contains('e')
    })
}

/// Whether `prog` run with `args` uses a flag that is not read-only.
pub(super) fn risky(prog: &str, args: &[String]) -> bool {
    if prog == "ps" {
        return ps_environment(args);
    }
    RISKY
        .iter()
        .find(|(p, _)| *p == prog)
        .is_some_and(|(_, flags)| args.iter().any(|a| flags.iter().any(|f| is(a, f))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(line: &str) -> bool {
        let w: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        risky(&w[0], &w[1..])
    }

    #[test]
    fn flags_that_run_print_secrets_or_write_are_risky() {
        for line in [
            "rg --pre ./x foo",
            "rg --pre=./x foo",
            "ps e",
            "ps auxe",
            "ps eww 1",
            "git -c core.pager=sh log",
            "git diff --ext-diff",
            "git log --output=/tmp/x",
            "kubectl get pods --token abc",
            "kubectl get pods --token=abc",
            "find . -fprint out",
            "sort -o out in",
            "tree -o out",
            "date -s 2020-01-01",
        ] {
            assert!(r(line), "{line}");
        }
    }

    #[test]
    fn plain_reading_is_not() {
        for line in [
            "rg foo",
            "rg --pretty foo",
            "ps aux",
            "ps -ef",
            "git log --oneline",
            "git diff --stat",
            "kubectl get pods",
            "find . -name x",
            "sort -u in",
            "tree -L 2",
            "date +%s",
            "ls -la",
        ] {
            assert!(!r(line), "{line}");
        }
    }
}
