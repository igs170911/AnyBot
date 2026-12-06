//! Every event kind named in the code is registered in `anybot_core::EVENTS`
//! (NFR-act-7). The store refuses unregistered kinds at run time in debug
//! builds; this scan also catches a kind on a path no test runs.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anybot_core::{CUT_SETTINGS, EVENTS, Lang, SETTINGS, event_def, text};

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(list) = std::fs::read_dir(dir) else {
        return;
    };
    for e in list.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "tests" && name != "test_support" {
                rs_files(&p, out);
            }
        } else if name.ends_with(".rs")
            && name != "tests.rs"
            && name != "test_support.rs"
            && !name.ends_with("_tests.rs")
        {
            out.push(p);
        }
    }
}

/// The code of a file without its inline test module.
fn production_part(src: &str) -> &str {
    src.find("#[cfg(test)]\nmod tests {")
        .map_or(src, |i| &src[..i])
}

/// The string literals of `src` (escapes skipped, `'"'` is not a string).
fn literals(src: &str) -> Vec<String> {
    let (mut out, mut cur, mut inside) = (Vec::new(), String::new(), false);
    let mut chars = src.chars().peekable();
    let mut prev = ' ';
    while let Some(c) = chars.next() {
        if inside {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => {
                    out.push(std::mem::take(&mut cur));
                    inside = false;
                }
                _ => cur.push(c),
            }
        } else if c == '"' && !(prev == '\'' && chars.peek() == Some(&'\'')) {
            inside = true;
        }
        prev = c;
    }
    out
}

/// `"word.word"` string literals.
fn dotted_literals(src: &str) -> Vec<String> {
    let word = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c == b'_');
    literals(src)
        .into_iter()
        .filter(|l| l.split_once('.').is_some_and(|(a, b)| word(a) && word(b)))
        .collect()
}

/// Endings that make a dotted literal a file name rather than an event kind.
const FILE_EXTS: [&str; 8] = ["db", "onnx", "json", "md", "txt", "zip", "toml", "log"];

/// Code that names an event kind: writing one, or matching on one.
const WRITES: [&str; 7] = [
    "NewEvent::new(",
    "emit(",
    "emit_step(",
    "append_for(",
    "thread_event(",
    "_EVENT: &str",
    "kind ==",
];

// NFR-act-7
#[test]
fn every_kind_in_the_code_is_registered() {
    let families: BTreeSet<&str> = EVENTS
        .iter()
        .filter_map(|d| d.kind.split_once('.').map(|(f, _)| f))
        .collect();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for c in std::fs::read_dir(&crates).unwrap().flatten() {
        rs_files(&c.path().join("src"), &mut files);
    }
    assert!(files.len() > 100, "found only {} files", files.len());
    let mut missing = BTreeSet::new();
    for file in &files {
        let src = std::fs::read_to_string(file).unwrap();
        for line in production_part(&src).lines() {
            // a literal in a line that writes or reads a kind counts whatever its family
            let marked = WRITES.iter().any(|m| line.contains(m));
            for lit in dotted_literals(line) {
                let family = lit.split_once('.').map_or("", |(f, _)| f);
                let setting =
                    SETTINGS.iter().any(|s| s.key == lit) || CUT_SETTINGS.contains(&lit.as_str());
                let catalog = text(Lang::ZhTw, &lit) != lit;
                // a file name in a family's word ("memory.db", "model.onnx") is not a kind
                let file_name = lit
                    .rsplit_once('.')
                    .is_some_and(|(_, ext)| FILE_EXTS.contains(&ext));
                // a browser protocol method ("browser.close" sent over CDP/BiDi) is not a kind
                let protocol = line.contains(&format!("call(\"{lit}\""));
                let kindish = (families.contains(family) || marked) && !file_name && !protocol;
                if kindish && !setting && !catalog && event_def(&lit).is_none() {
                    missing.insert(format!("{lit} ({})", file.display()));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "event kinds not registered in crates/core/src/events/kinds.rs: {missing:#?}"
    );
}

#[test]
fn the_scan_finds_literals() {
    let src = r#"x('"', "tool.call", "a.txt", "esc \" x.y", "not dotted", "Bad.Case");"#;
    assert_eq!(dotted_literals(src), ["tool.call", "a.txt"]);
}
