//! Commands that check code by running it: the project's tests, type check, lint or build. One that
//! ends with 0 checks the code files changed before it, though it names none of them (INV-rule-1).

/// Files a test run says nothing about: words, not code.
const DOCUMENTS: &[&str] = &["md", "txt", "rst", "csv", "tsv", "html", "docx", "pdf"];

/// Programs that do nothing but check.
const CHECKERS: &[&str] = &[
    "vitest",
    "jest",
    "pytest",
    "tsc",
    "mypy",
    "pyright",
    "ruff",
    "eslint",
    "biome",
    "playwright",
    "phpunit",
    "rspec",
    "ctest",
    "nextest",
];

/// Programs whose first word says what they do.
const TASKS: &[(&str, &[&str])] = &[
    ("cargo", &["test", "nextest", "check", "clippy", "build"]),
    ("go", &["test", "build", "vet"]),
    ("swift", &["test", "build"]),
    ("dotnet", &["test", "build"]),
    ("mvn", &["test", "verify", "package", "compile"]),
    ("gradle", &["test", "check", "build"]),
    ("gradlew", &["test", "check", "build"]),
    ("flutter", &["test", "analyze", "build"]),
];

/// Programs that run another one, or a task the project named.
const RUNNERS: &[&str] = &[
    "npm", "npx", "pnpm", "yarn", "bun", "bunx", "uv", "poetry", "make",
];

/// What a project calls its own checks.
const NAMED: &[&str] = &["test", "check", "lint", "build", "type", "tsc"];

/// Asked for, these run nothing.
const IDLE: &[&str] = &[
    "--help",
    "-h",
    "--version",
    "-V",
    "--no-run",
    "--list",
    "-n",
    "--dry-run",
];

/// Whether `path` is a file a test run says something about.
fn is_code(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    !DOCUMENTS.contains(&ext.to_ascii_lowercase().as_str())
}

/// Whether the command, having ended with 0, checked the code file `path`. Its parts may only be
/// joined with `&&`: behind `|`, `;` or `||` the 0 can be another program's.
pub(super) fn tested(command: &str, path: &str) -> bool {
    let plain = command.replace("2>&1", "");
    let mut parts = plain.trim().split("&&").peekable();
    let hides = |p: &str| p.contains(['|', ';', '&', '\n', '`', '$']);
    is_code(path)
        && !plain.trim().split("&&").any(hides)
        && parts.any(|p| {
            let words: Vec<&str> = p.split_whitespace().collect();
            !words.iter().any(|w| IDLE.contains(w)) && runs_a_check(&words)
        })
}

fn runs_a_check(words: &[&str]) -> bool {
    // `CI=1 npm test`
    let from = words.iter().position(|w| !w.contains('=')).unwrap_or(0);
    let Some((first, rest)) = words.get(from..).and_then(<[&str]>::split_first) else {
        return false;
    };
    let program = first.rsplit('/').next().unwrap_or(first);
    let mut plain = rest.iter().filter(|w| !w.starts_with(['-', '+']));
    if CHECKERS.contains(&program) {
        return true;
    }
    if let Some((_, tasks)) = TASKS.iter().find(|(p, _)| *p == program) {
        return plain.next().is_some_and(|t| tasks.contains(t));
    }
    match program {
        "node" => rest.contains(&"--test"),
        "python" | "python3" => rest
            .windows(2)
            .any(|w| w[0] == "-m" && (CHECKERS.contains(&w[1]) || w[1] == "unittest")),
        "make" if rest.is_empty() => true,
        _ if RUNNERS.contains(&program) => {
            rest.iter().enumerate().any(|(i, w)| match *w {
                "run" | "exec" | "--" => {
                    rest.get(i + 1).is_some_and(|n| is_named(n)) || runs_a_check(&rest[i + 1..])
                }
                _ => i == 0 && (is_named(w) || CHECKERS.contains(w)),
            }) || (program == "make" && plain.any(|t| is_named(t)))
        }
        _ => false,
    }
}

/// `test`, `test:unit`, `typecheck`, `check-fast`: what a project calls a check.
fn is_named(task: &str) -> bool {
    !task.starts_with('-')
        && NAMED
            .iter()
            .any(|n| task.split([':', '-', '_']).any(|w| w.starts_with(n)))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::tested;

    const RUN: &[&str] = &[
        "npm test",
        "npm run test:unit",
        "npm run typecheck",
        "npm exec --no -- vitest run src/a.test.ts",
        "npx tsc --noEmit",
        "pnpm lint",
        "yarn build",
        "cargo test -p core add",
        "cargo +nightly clippy",
        "make",
        "make check-fast",
        "make -j4 test",
        "go test ./...",
        "node --test",
        "python3 -m pytest -q",
        "uv run pytest",
        "./gradlew test",
        "CI=1 npm test",
    ];

    const NOT: &[&str] = &[
        "echo ok",
        "echo npm test",
        "ls",
        "npm install",
        "npm run dev",
        "npx prettier --write a.ts",
        "cargo run",
        "cargo test --no-run",
        "cargo add serde",
        "make clean",
        "make -n test",
        "node a.js",
        "python3 a.py",
        "git commit -m test",
        "pytest --version",
        "",
        "&&",
    ];

    // INV-rule-1
    #[test]
    fn running_the_projects_checks_checks_the_code() {
        for c in RUN {
            assert!(tested(c, "src/a.rs"), "{c}");
            assert!(tested(&format!("cd web && {c} 2>&1"), "src/a.rs"), "{c}");
            assert!(!tested(c, "docs/a.md"), "no test reads a note: {c}");
        }
        for c in NOT {
            assert!(!tested(c, "src/a.rs"), "{c}");
        }
    }

    proptest! {
        // INV-rule-1: when the 0 may be another program's, nothing was checked
        #[test]
        fn a_check_whose_result_is_hidden_is_none(
            i in 0..RUN.len(),
            tail in prop_oneof![Just("| tail -5"), Just("; echo done"), Just("|| true"), Just("&"), Just("\necho x")],
        ) {
            let c = format!("{} {tail}", RUN[i]);
            prop_assert!(!tested(&c, "src/a.rs"));
        }

        #[test]
        fn any_words_are_read_without_panic(c in ".{0,60}", p in ".{0,20}") {
            let _ = tested(&c, &p);
        }
    }
}
