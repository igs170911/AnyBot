//! Which checker a changed file belongs to, told from the project's own files.

use std::path::{Path, PathBuf};

use super::shown;

/// One command that checks part of the project without changing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Checker {
    /// Its program, for telling it apart.
    pub name: &'static str,
    /// The command line, run in the project's folder.
    pub line: String,
}

impl Checker {
    /// Whether the command `line` runs this checker (or, for cargo and go, builds or tests, which checks too).
    pub fn is_in(&self, line: &str) -> bool {
        let words: Vec<&str> = line
            .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .collect();
        match self.name {
            "cargo" => words.windows(2).any(|w| {
                w[0] == "cargo" && matches!(w[1], "check" | "build" | "test" | "clippy" | "run")
            }),
            "go" => words
                .windows(2)
                .any(|w| w[0] == "go" && matches!(w[1], "vet" | "build" | "test")),
            name => words.contains(&name),
        }
    }
}

/// The checkers of `files` (real paths) in the project `dir`, each once.
pub(super) fn of(dir: &Path, files: &[PathBuf]) -> Vec<Checker> {
    let mut out: Vec<Checker> = Vec::new();
    for f in files {
        let found = match f.extension().and_then(|e| e.to_str()).unwrap_or_default() {
            "rs" => cargo(dir, f),
            "ts" | "tsx" | "mts" | "cts" => tsc(dir, f),
            "go" => go(dir, f),
            "py" | "pyi" => python(dir, f),
            _ => None,
        };
        if let Some(c) = found
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}

/// The nearest folder from `file` up to the project that holds `name`.
fn above<'a>(dir: &Path, file: &'a Path, name: &str) -> Option<&'a Path> {
    file.ancestors()
        .skip(1)
        .take_while(|d| d.starts_with(dir))
        .find(|d| d.join(name).exists())
}

fn cargo(dir: &Path, file: &Path) -> Option<Checker> {
    let at = shown(dir, &above(dir, file, "Cargo.toml")?.join("Cargo.toml"))?;
    Some(Checker {
        name: "cargo",
        line: format!("cargo check --quiet --message-format short --manifest-path {at}"),
    })
}

/// Only with the project's own TypeScript, already installed.
fn tsc(dir: &Path, file: &Path) -> Option<Checker> {
    let at = above(dir, file, "tsconfig.json")?;
    let bin = above(dir, file, "node_modules/.bin/tsc")?.join("node_modules/.bin/tsc");
    // a tsconfig.json that only points at others checks nothing by itself (Vite makes such a pair)
    let config = ["tsconfig.app.json", "tsconfig.json"]
        .map(|n| at.join(n))
        .into_iter()
        .find(|p| p.exists())?;
    let (bin, config) = (shown(dir, &bin)?, shown(dir, &config)?);
    Some(Checker {
        name: "tsc",
        line: format!("{bin} --noEmit --pretty false -p {config}"),
    })
}

fn go(dir: &Path, file: &Path) -> Option<Checker> {
    let at = shown(dir, above(dir, file, "go.mod")?)?;
    let at = if at.is_empty() { "." } else { at.as_str() };
    Some(Checker {
        name: "go",
        line: format!("go vet -C {at} ./..."),
    })
}

/// Only a project that says it is checked: Python that never was has errors nobody wants to hear of.
fn python(dir: &Path, file: &Path) -> Option<Checker> {
    let has = |name: &str, mark: &str| {
        std::fs::read_to_string(dir.join(name)).is_ok_and(|t| t.contains(mark))
    };
    let name = if dir.join("pyrightconfig.json").exists() || has("pyproject.toml", "[tool.pyright]")
    {
        "pyright"
    } else if dir.join("mypy.ini").exists()
        || dir.join(".mypy.ini").exists()
        || has("pyproject.toml", "[tool.mypy")
        || has("setup.cfg", "[mypy")
    {
        "mypy"
    } else {
        return None;
    };
    let own = [".venv/bin", "venv/bin"]
        .map(|b| format!("{b}/{name}"))
        .into_iter()
        .find(|b| dir.join(b).exists());
    let bin = own.unwrap_or_else(|| name.to_owned());
    Some(Checker {
        name,
        line: format!("{bin} {}", shown(dir, file)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let d = anybot_store::scratch::path("agent-tests", &format!("checkers-{name}"));
        let _ = std::fs::remove_dir_all(&d);
        for (f, text) in files {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        std::fs::canonicalize(d).unwrap()
    }

    fn lines(dir: &Path, files: &[&str]) -> Vec<String> {
        let files: Vec<PathBuf> = files.iter().map(|f| dir.join(f)).collect();
        of(dir, &files).into_iter().map(|c| c.line).collect()
    }

    #[test]
    fn each_file_is_checked_by_what_its_own_part_of_the_project_uses() {
        let d = project(
            "mixed",
            &[
                ("Cargo.toml", ""),
                ("crates/a/Cargo.toml", ""),
                ("web/tsconfig.json", "{}"),
                ("web/node_modules/.bin/tsc", ""),
                ("svc/go.mod", ""),
            ],
        );
        let got = lines(
            &d,
            &[
                "crates/a/src/x.rs",
                "crates/a/src/y.rs",
                "web/src/App.tsx",
                "svc/m.go",
                "README.md",
            ],
        );
        assert_eq!(
            got,
            [
                "cargo check --quiet --message-format short --manifest-path crates/a/Cargo.toml",
                "web/node_modules/.bin/tsc --noEmit --pretty false -p web/tsconfig.json",
                "go vet -C svc ./...",
            ]
        );
    }

    #[test]
    fn nothing_is_checked_that_the_project_does_not_check_itself() {
        let d = project(
            "none",
            &[
                ("tsconfig.json", "{}"),
                ("a.py", ""),
                ("we ird/Cargo.toml", ""),
            ],
        );
        assert!(lines(&d, &["src/a.ts", "a.py", "a.rs", "we ird/a.rs"]).is_empty());
        let d = project(
            "py",
            &[
                ("pyproject.toml", "[tool.mypy]\nstrict = true"),
                (".venv/bin/mypy", ""),
                ("tsconfig.json", ""),
                ("tsconfig.app.json", ""),
                ("node_modules/.bin/tsc", ""),
            ],
        );
        assert_eq!(
            lines(&d, &["app/a.py", "src/a.ts"]),
            [
                ".venv/bin/mypy app/a.py",
                "node_modules/.bin/tsc --noEmit --pretty false -p tsconfig.app.json"
            ]
        );
    }

    #[test]
    fn a_checker_is_seen_in_a_command_line() {
        let c = |name| Checker {
            name,
            line: String::new(),
        };
        assert!(c("cargo").is_in("cd x && cargo test -p a"));
        assert!(!c("cargo").is_in("cargo fmt"));
        assert!(c("tsc").is_in("npm exec --no -- tsc --noEmit"));
        assert!(c("go").is_in("go vet ./..."));
        assert!(!c("mypy").is_in("python3 a.py"));
    }
}
