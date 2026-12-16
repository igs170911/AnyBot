//! The step detail of a file an external agent changed itself: the same
//! `diff` detail the built-in edit tool gives, so the chat shows the file
//! the same way, with its path taken from the work folder.

use std::path::Path;

use anybot_provider::FileEdit;
use anybot_tools::paths::{real_path, shown};
use serde_json::{Value, json};

/// Most characters of the diff text kept (as the edit tool keeps).
const MAX_DIFF: usize = 20_000;
/// Lines of the file shown around a change.
const CONTEXT: usize = 3;

/// The detail of the step for `edit`: its path relative to the work folder
/// (as the edit tool writes it; a file outside keeps its full path, which the
/// chat does not offer as a card). `None` when the agent gave a path that is
/// not absolute, since there is no telling where it is taken from.
pub(super) fn detail(work: &Path, home: &Path, edit: &FileEdit) -> Option<Value> {
    let raw = edit.path.trim();
    if !Path::new(raw).is_absolute() {
        return None;
    }
    let name = shown(work, &real_path(raw, home, work));
    let (diff, added, removed) = edit
        .change
        .as_ref()
        .map_or((String::new(), 0, 0), |(old, new)| unified(&name, old, new));
    Some(json!({
        "kind": "diff",
        "path": name,
        "created": edit.created,
        "added": added,
        "removed": removed,
        "cut": diff.chars().count() > MAX_DIFF,
        "diff": diff.chars().take(MAX_DIFF).collect::<String>(),
    }))
}

/// A unified diff of one change: the lines that differ between the common
/// start and the common end of the two texts, with a few lines around them.
fn unified(name: &str, old: &str, new: &str) -> (String, usize, usize) {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let top = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[top..]
        .iter()
        .rev()
        .zip(b[top..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (gone, come) = (&a[top..a.len() - end], &b[top..b.len() - end]);
    let (before, after) = (top.min(CONTEXT), end.min(CONTEXT));
    let mut text = format!("--- a/{name}\n+++ b/{name}\n");
    text.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        top - before + 1,
        before + gone.len() + after,
        top - before + 1,
        before + come.len() + after
    ));
    for l in &a[top - before..top] {
        text.push_str(&format!(" {l}\n"));
    }
    for l in gone {
        text.push_str(&format!("-{l}\n"));
    }
    for l in come {
        text.push_str(&format!("+{l}\n"));
    }
    for l in &a[a.len() - end..a.len() - end + after] {
        text.push_str(&format!(" {l}\n"));
    }
    (text, come.len(), gone.len())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anybot_provider::FileEdit;

    use super::{detail, unified};

    fn edit(path: &str, change: Option<(&str, &str)>) -> FileEdit {
        FileEdit {
            path: path.to_owned(),
            created: change.is_some_and(|(o, _)| o.is_empty()),
            change: change.map(|(o, n)| (o.to_owned(), n.to_owned())),
        }
    }

    #[test]
    fn a_path_in_the_work_folder_is_written_relative() {
        let d = detail(
            Path::new("/w"),
            Path::new("/h"),
            &edit("/w/sub/a.md", Some(("", "x\n"))),
        )
        .unwrap_or_default();
        assert_eq!(d["kind"], "diff");
        assert_eq!(d["path"], "sub/a.md");
        assert_eq!(d["created"], true);
        assert_eq!(
            (d["added"].as_u64(), d["removed"].as_u64()),
            (Some(1), Some(0))
        );
    }

    #[test]
    fn a_path_outside_stays_absolute_and_a_relative_one_gives_nothing() {
        let out = detail(Path::new("/w"), Path::new("/h"), &edit("/etc/x", None));
        assert_eq!(out.map(|d| d["path"].clone()), Some("/etc/x".into()));
        assert!(detail(Path::new("/w"), Path::new("/h"), &edit("a.md", None)).is_none());
    }

    #[test]
    fn no_texts_gives_an_empty_diff() {
        let d = detail(Path::new("/w"), Path::new("/h"), &edit("/w/a", None)).unwrap_or_default();
        assert_eq!(d["diff"], "");
        assert_eq!(d["created"], false);
    }

    #[test]
    fn only_the_lines_that_differ_are_marked() {
        let (text, added, removed) = unified("f", "a\nb\nc\nd\ne\nf\ng\n", "a\nb\nc\nX\ne\nf\ng\n");
        assert_eq!((added, removed), (1, 1));
        assert!(text.contains("-d\n+X\n"), "{text}");
        assert!(text.contains("@@ -1,7 +1,7 @@"), "{text}");
        let (same, a, r) = unified("f", "a\n", "a\n");
        assert_eq!((a, r), (0, 0));
        assert!(same.contains("@@"));
    }
}
