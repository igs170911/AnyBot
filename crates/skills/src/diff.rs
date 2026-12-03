//! What changed between two versions of a skill, file by file, for the
//! confirm card (FR-skill-6, FR-skill-4): which files came, went or changed,
//! and for text files the lines.

use std::collections::BTreeMap;

use anybot_store::SkillFile;

/// Longest text (in lines) a line-by-line difference is worked out for.
const MAX_LINES: usize = 1500;

/// What happened to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Not in the old version.
    Added,
    /// In both, with different bytes.
    Changed,
    /// Not in the new version.
    Removed,
}

impl Kind {
    /// The word the API uses.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Changed => "changed",
            Self::Removed => "removed",
        }
    }
}

/// One file that is not the same in both versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Its path.
    pub path: String,
    /// What happened.
    pub kind: Kind,
    /// Lines of a text file: `+ new line`, `- old line`; empty for binary or very long files.
    pub lines: Vec<String>,
}

/// The files that differ between `old` and `new`, by path.
pub fn changes(old: &[SkillFile], new: &[SkillFile]) -> Vec<Change> {
    let before: BTreeMap<&str, &SkillFile> = old.iter().map(|f| (f.path.as_str(), f)).collect();
    let after: BTreeMap<&str, &SkillFile> = new.iter().map(|f| (f.path.as_str(), f)).collect();
    let mut paths: Vec<&str> = before.keys().chain(after.keys()).copied().collect();
    paths.sort_unstable();
    paths.dedup();
    let mut out = Vec::new();
    for path in paths {
        let (kind, a, b) = match (before.get(path), after.get(path)) {
            (None, Some(n)) => (Kind::Added, &[][..], &n.content[..]),
            (Some(o), None) => (Kind::Removed, &o.content[..], &[][..]),
            (Some(o), Some(n)) if o.hash != n.hash => {
                (Kind::Changed, &o.content[..], &n.content[..])
            }
            _ => continue,
        };
        out.push(Change {
            path: path.to_owned(),
            kind,
            lines: line_diff(a, b),
        });
    }
    out
}

/// `- ` and `+ ` lines for what differs between two texts (nothing for binary or huge ones).
pub fn line_diff(old: &[u8], new: &[u8]) -> Vec<String> {
    let (Ok(old), Ok(new)) = (std::str::from_utf8(old), std::str::from_utf8(new)) else {
        return Vec::new();
    };
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    if a.len() > MAX_LINES || b.len() > MAX_LINES {
        return Vec::new();
    }
    // longest common subsequence, from the ends
    let mut lcs = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i][j + 1] > lcs[i + 1][j]) {
            out.push(format!("+ {}", b[j]));
            j += 1;
        } else {
            out.push(format!("- {}", a[i]));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(path: &str, text: &str) -> SkillFile {
        SkillFile::new(path, text.as_bytes().to_vec())
    }

    #[test]
    fn lines_that_changed_are_listed_and_the_rest_is_not() {
        let d = line_diff(b"a\nb\nc\n", b"a\nB\nc\nd\n");
        assert_eq!(d, ["- b", "+ B", "+ d"]);
        assert!(line_diff(b"same", b"same").is_empty());
        assert!(line_diff(&[0xff, 0xfe], b"x").is_empty());
    }

    #[test]
    fn files_are_added_changed_or_removed() {
        let old = [f("SKILL.md", "one"), f("a.md", "x"), f("gone.md", "y")];
        let new = [f("SKILL.md", "two"), f("a.md", "x"), f("new.md", "z")];
        let c = changes(&old, &new);
        let kinds: Vec<_> = c.iter().map(|c| (c.path.as_str(), c.kind.word())).collect();
        assert_eq!(
            kinds,
            [
                ("SKILL.md", "changed"),
                ("gone.md", "removed"),
                ("new.md", "added")
            ]
        );
        assert_eq!(c[0].lines, ["- one", "+ two"]);
    }
}
