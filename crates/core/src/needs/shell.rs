//! The list as shell functions for `install.sh`, so the installer reads the
//! same list as the program (written by `make gen-types`, a test fails when the
//! script's copy is out of date).

use std::fmt::Write;

use super::{Find, NEEDS, NODE_DIR, NeedDef, PYTHON_DIR};

/// The line the generated part of `install.sh` starts with.
pub const SHELL_BEGIN: &str =
    "# >>> needs: made by `make gen-types` from crates/core/src/needs.rs; do not edit";
/// The line it ends with.
pub const SHELL_END: &str = "# <<< needs";

/// A path as the script looks for it: `~/` is `$HOME`, the rest is under `$R`
/// (empty, or a test's fake root).
fn at(path: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) => format!("\"$HOME/{rest}\""),
        None => format!("\"$R{path}\""),
    }
}

fn program_paths(names: &[&str], dirs: &[&str], mac: &[&str]) -> String {
    let mut out: Vec<String> = names
        .iter()
        .flat_map(|n| dirs.iter().map(move |d| at(&format!("{d}/{n}"))))
        .collect();
    out.extend(mac.iter().map(|m| at(m)));
    out.join(" ")
}

fn have_line(n: &NeedDef) -> String {
    let body = match n.find {
        Find::Program { names, dirs, mac } => {
            format!("have_program {}", program_paths(names, dirs, mac))
        }
        Find::Font { words, dirs } => {
            let dirs: Vec<String> = dirs.iter().map(|d| at(d)).collect();
            format!("have_font '{}' {}", words.join(" "), dirs.join(" "))
        }
        Find::Python { names, dirs, .. } => {
            format!("have_python {}", program_paths(names, dirs, &[]))
        }
        Find::Node { dirs, min } => {
            format!("have_node {min} {}", program_paths(&["node"], dirs, &[]))
        }
        Find::PythonLibs { .. } => "have_python_libs".to_owned(),
        // AnyBot fetches it itself the first time the screen tool is used (FR-scr-21)
        Find::Bundled => "return 0".to_owned(),
        Find::Sandbox => "have_sandbox".to_owned(),
    };
    format!("    {}) {body} ;;\n", n.id)
}

fn applies_line(n: &NeedDef) -> String {
    let desk = if n.desktop_only {
        "[ \"$3\" = 1 ] && "
    } else {
        ""
    };
    format!(
        "    {}) case $2 in {}) {desk}return 0 ;; esac ;;\n",
        n.id,
        n.on.join("|")
    )
}

fn python_libs() -> (&'static [&'static str], &'static [&'static str]) {
    NEEDS
        .iter()
        .find_map(|n| match n.find {
            Find::PythonLibs { modules, pip } => Some((modules, pip)),
            _ => None,
        })
        .unwrap_or((&[], &[]))
}

fn python_min() -> (u32, u32) {
    NEEDS
        .iter()
        .find_map(|n| match n.find {
            Find::Python { min, .. } => Some(min),
            _ => None,
        })
        .unwrap_or((3, 0))
}

/// The generated part of `install.sh`, from [`SHELL_BEGIN`] to [`SHELL_END`] with both lines.
pub fn shell_block() -> String {
    let ids: Vec<&str> = NEEDS.iter().map(|n| n.id).collect();
    let (modules, pip) = python_libs();
    let (major, minor) = python_min();
    let mut s = format!("{SHELL_BEGIN}\n");
    let _ = writeln!(s, "NEEDS='{}'", ids.join(" "));
    let _ = writeln!(s, "NODE_DIR='{NODE_DIR}'\nPY_DIR='{PYTHON_DIR}'");
    let _ = writeln!(s, "PY_MODULES='{}'", modules.join(" "));
    let _ = writeln!(s, "PIP_PACKAGES='{}'", pip.join(" "));
    let _ = writeln!(s, "PY_MIN_MAJOR={major}\nPY_MIN_MINOR={minor}");
    s.push_str("# need_applies <id> <os> <desktop 0|1>\nneed_applies() {\n  case $1 in\n");
    for n in NEEDS {
        s.push_str(&applies_line(n));
    }
    s.push_str("  esac\n  return 1\n}\n# need_have <id>: whether it is here\nneed_have() {\n  case $1 in\n");
    for n in NEEDS {
        s.push_str(&have_line(n));
    }
    s.push_str("    *) return 1 ;;\n  esac\n}\n# need_packages <id> <manager>: its packages (a|b: the first the manager knows; cask:x a Homebrew cask)\nneed_packages() {\n  case \"$1:$2\" in\n");
    for n in NEEDS {
        for (m, p) in n.packages {
            let _ = writeln!(s, "    {}:{m}) echo '{p}' ;;", n.id);
        }
    }
    s.push_str("  esac\n}\n");
    s.push_str(SHELL_END);
    s.push('\n');
    s
}

/// `script` with its generated part (between [`SHELL_BEGIN`] and [`SHELL_END`]) made anew; `None` when it has none.
pub fn with_shell_block(script: &str) -> Option<String> {
    let start = script.find(SHELL_BEGIN)?;
    let end = start + script[start..].find(SHELL_END)? + SHELL_END.len();
    let rest = script[end..].strip_prefix('\n').unwrap_or(&script[end..]);
    Some(format!("{}{}{rest}", &script[..start], shell_block()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-set-32
    #[test]
    fn the_block_has_every_need_and_its_packages() {
        let b = shell_block();
        assert!(b.starts_with(SHELL_BEGIN) && b.trim_end().ends_with(SHELL_END));
        for n in NEEDS {
            assert!(b.contains(&format!("    {}) ", n.id)), "{}", n.id);
        }
        assert!(b.contains("browser:apt-get) echo 'chromium|chromium-browser' ;;"));
        assert!(b.contains("\"$R/Applications/Google Chrome.app/Contents/MacOS/Google Chrome\""));
        assert!(b.contains("\"$HOME/.local/bin/chromium\""));
        assert!(b.contains("atspi) case $2 in linux) [ \"$3\" = 1 ] && return 0"));
        assert!(b.contains("PIP_PACKAGES='pypdf pdfplumber openpyxl python-docx python-pptx'"));
        assert!(b.contains("PY_MIN_MAJOR=3\nPY_MIN_MINOR=9"));
    }

    #[test]
    fn the_block_is_put_between_its_lines_once() {
        let script = format!("a\n{SHELL_BEGIN}\nold\n{SHELL_END}\nb\n");
        let new = with_shell_block(&script).unwrap();
        assert_eq!(new, format!("a\n{}b\n", shell_block()));
        assert_eq!(with_shell_block(&new), Some(new.clone()));
        assert_eq!(with_shell_block("no block"), None);
    }

    #[test]
    fn nothing_in_the_list_can_break_out_of_its_quotes() {
        for n in NEEDS {
            let mut words: Vec<&str> = n.packages.iter().map(|(_, p)| *p).collect();
            match n.find {
                Find::Program { names, dirs, mac } => {
                    words.extend(names.iter().chain(dirs).chain(mac));
                }
                Find::Font { words: w, dirs } => words.extend(w.iter().chain(dirs)),
                Find::Python { names, dirs, .. } => words.extend(names.iter().chain(dirs)),
                Find::Node { dirs, .. } => words.extend(dirs),
                Find::PythonLibs { modules, pip } => words.extend(modules.iter().chain(pip)),
                Find::Bundled | Find::Sandbox => {}
            }
            for w in words {
                assert!(!w.contains(['\'', '"', '$', '`', '\\']), "{w}");
            }
        }
    }
}
