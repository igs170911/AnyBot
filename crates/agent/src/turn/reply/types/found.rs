//! The errors in what a checker printed, those in the changed files first.

use std::path::{Path, PathBuf};

use crate::code_words as words;

/// Errors told at most, and characters of one.
const MOST: usize = 15;
const LONG: usize = 300;

/// The lines that name an error at a place in a file.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Found {
    /// In the files the turn changed.
    pub here: Vec<String>,
    /// In others: they may use what was changed, or were wrong before.
    pub elsewhere: Vec<String>,
}

/// The file a line `path:3:5: …`, `path(3,5): …` or `path:3:5 - …` is about.
fn file_of(line: &str) -> Option<&str> {
    let line = line.trim_start().trim_start_matches("vet: ");
    let at = line.char_indices().find(|(i, c)| {
        let digit = line[i + c.len_utf8()..].starts_with(|n: char| n.is_ascii_digit());
        matches!(c, ':' | '(') && digit && *i > 0
    })?;
    let path = &line[..at.0];
    let file = Path::new(path).extension().is_some();
    (file && !path.contains(": ")).then(|| path.trim_start_matches("./"))
}

/// Whether the line says something is wrong: compilers say `error`; `go vet` only prints what is.
fn wrong(line: &str, file: &str) -> bool {
    line.contains("error") || (file.ends_with(".go") && !line.contains("warning"))
}

impl Found {
    /// Read `text`; `files` are the changed ones.
    pub fn read(text: &str, files: &[PathBuf]) -> Self {
        let mut out = Self::default();
        for line in text.lines() {
            let Some(file) = file_of(line).filter(|f| wrong(line, f)) else {
                continue;
            };
            let said: String = line.trim().chars().take(LONG).collect();
            let list = if files.iter().any(|f| f.ends_with(file)) {
                &mut out.here
            } else {
                &mut out.elsewhere
            };
            if !list.contains(&said) {
                list.push(said);
            }
        }
        out
    }

    /// The errors as the model is told them; `None` when there are none.
    pub fn words(&self, command: &str) -> Option<String> {
        let total = self.here.len() + self.elsewhere.len();
        if total == 0 {
            return None;
        }
        let here = &self.here[..self.here.len().min(MOST)];
        let left = MOST - here.len();
        let elsewhere = &self.elsewhere[..self.elsewhere.len().min(left)];
        let more = total - here.len() - elsewhere.len();
        Some(words::type_errors_of(command, here, elsewhere, more))
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn each_checker_s_way_of_writing_an_error_is_read() {
        let files = [
            PathBuf::from("/p/src/a.rs"),
            "/p/web/src/b.ts".into(),
            "/p/m.go".into(),
            "/p/app/c.py".into(),
        ];
        let text = "exit code 1\n\
            src/a.rs:3:5: error[E0308]: mismatched types\n\
            src/a.rs:9:1: warning: unused variable\n\
            web/src/b.ts(4,7): error TS2322: Type 'string' is not assignable to type 'number'.\n\
            web/src/other.ts(1,1): error TS2554: Expected 2 arguments, but got 1.\n\
            vet: ./m.go:5:2: undefined: x\n\
            app/c.py:8: error: Incompatible return value\n  \
            /p/app/c.py:9:2 - error: \"x\" is not defined\n\
            error: could not compile `a` (lib) due to 1 previous error\n\
            Found 1 error in 1 file (checked 1 source file)";
        let f = Found::read(text, &files);
        assert_eq!(f.here.len(), 5, "{f:?}");
        assert_eq!(
            f.elsewhere,
            ["web/src/other.ts(1,1): error TS2554: Expected 2 arguments, but got 1."]
        );
        assert_eq!(
            Found::read("all good\n12:30:01 error", &files),
            Found::default()
        );
        assert!(Found::default().words("tsc").is_none());
    }

    proptest! {
        #[test]
        fn any_text_is_read_and_no_more_than_the_most_is_told(
            text in "([a-z./]{0,8}(:|\\()?[0-9]{0,2}[:,) ]{0,3}(error)?[^x]{0,6}\n){0,40}", n in 0usize..40
        ) {
            let mut text = text;
            (0..n).for_each(|i| text.push_str(&format!("src/f{i}.rs:{i}:1: error: no\n")));
            let f = Found::read(&text, &[PathBuf::from("/p/src/f1.rs")]);
            prop_assert!(f.here.len() + f.elsewhere.len() >= n);
            let said = f.words("cargo check").unwrap_or_default();
            prop_assert!(said.lines().filter(|l| l.starts_with("- ")).count() <= MOST);
        }
    }
}
