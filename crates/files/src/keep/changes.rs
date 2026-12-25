//! What differs between two snapshots of a project: the files, and the lines in them.

use serde::Serialize;

use super::KeepError;
use super::git::Store;

/// Longest patch of one file that is shown, in bytes.
const MAX_PATCH: usize = 200_000;
/// All the patches together, at most.
const MAX_ALL: usize = 2_000_000;
/// Files listed, at most.
const MAX_LISTED: usize = 1_000;

/// One file that changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    /// Its path, from the project folder.
    pub path: String,
    /// What it was called, when it was renamed.
    pub was: Option<String>,
    /// `added`, `deleted`, `renamed` or `changed`.
    pub how: &'static str,
    /// Lines added.
    pub added: u32,
    /// Lines taken away.
    pub removed: u32,
    /// The lines (`@@`, ` `, `+`, `-`); `None` when they are not text or too many.
    pub patch: Option<String>,
}

/// Everything that changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// The files, by path.
    pub files: Vec<Changed>,
    /// Files that changed but are not listed, because there are too many.
    pub more: usize,
}

/// One entry of git's raw list: the mode and content it gets, its letter, and its names.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Raw {
    pub mode: String,
    pub blob: String,
    pub how: char,
    pub path: String,
    pub was: Option<String>,
}

/// The list `git diff --raw -z` printed.
pub(super) fn raw(out: &[u8]) -> Vec<Raw> {
    let mut parts = out
        .split(|b| *b == 0)
        .map(|p| String::from_utf8_lossy(p).into_owned());
    let mut list = Vec::new();
    while let Some(head) = parts.next() {
        let mut words = head.split(' ');
        let (Some(mode), Some(blob), Some(how)) = (words.nth(1), words.nth(1), words.next()) else {
            continue;
        };
        let Some(first) = parts.next() else { break };
        let how = how.chars().next().unwrap_or('M');
        let (was, path) = if matches!(how, 'R' | 'C') {
            (Some(first), parts.next().unwrap_or_default())
        } else {
            (None, first)
        };
        list.push(Raw {
            mode: mode.to_owned(),
            blob: blob.to_owned(),
            how,
            path,
            was,
        });
    }
    list
}

/// The files that differ between two snapshots; a renamed file is one gone and one new unless `renames`.
pub(super) async fn between(
    store: &Store,
    from: &str,
    to: &str,
    renames: bool,
) -> Result<Vec<Raw>, KeepError> {
    let find = if renames { "-M" } else { "--no-renames" };
    let args = ["diff", "--raw", "-z", "--abbrev=64", find, from, to];
    Ok(raw(&store.git(&args, None, None).await?))
}

/// What changed from one snapshot to another, with the lines.
pub(super) async fn read(store: &Store, from: &str, to: &str) -> Result<Changes, KeepError> {
    let list = between(store, from, to, true).await?;
    let args = [
        "diff",
        "-p",
        "-U3",
        "-M",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        from,
        to,
    ];
    let all = store.git(&args, None, None).await?;
    let patches = patches(&String::from_utf8_lossy(&all));
    // a file that became a link is printed as two; then nobody knows whose lines are whose
    let matched = patches.len() == list.len();
    let more = list.len().saturating_sub(MAX_LISTED);
    let mut left = MAX_ALL;
    let mut files = Vec::new();
    for (i, r) in list.into_iter().take(MAX_LISTED).enumerate() {
        let patch = patches.get(i).filter(|_| matched).cloned().flatten();
        let count = |sign: char| {
            let of = patch.as_deref().unwrap_or_default();
            u32::try_from(of.lines().filter(|l| l.starts_with(sign)).count()).unwrap_or(u32::MAX)
        };
        let (added, removed) = (count('+'), count('-'));
        let patch = patch.filter(|p| p.len() <= MAX_PATCH && p.len() <= left);
        left -= patch.as_ref().map_or(0, String::len);
        files.push(Changed {
            path: store.short(&r.path).to_owned(),
            was: r.was.map(|w| store.short(&w).to_owned()),
            how: match r.how {
                'A' => "added",
                'D' => "deleted",
                'R' => "renamed",
                _ => "changed",
            },
            added,
            removed,
            patch,
        });
    }
    Ok(Changes { files, more })
}

/// The lines of each file of a whole patch, in its order: from the first `@@`; `None` when the
/// file is not text; empty when only its name or mode changed.
fn patches(all: &str) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::new();
    let mut inside = false;
    for line in all.split_inclusive('\n') {
        // the lines of a file all begin with one of ` +-\@`: this can only be the next file
        if line.starts_with("diff --git ") {
            out.push(Some(String::new()));
            inside = false;
            continue;
        }
        let Some(last) = out.last_mut() else { continue };
        if !inside && line.starts_with("Binary files ") {
            *last = None;
        }
        inside = inside || line.starts_with("@@");
        if inside && let Some(text) = last {
            text.push_str(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_is_cut_at_each_file_whatever_its_lines_say() {
        let all = "diff --git a/x b/x\nindex 1..2 100644\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n \
                   diff --git a/no b/no\n-Binary files a and b differ\n+--- a\n\\ No newline at end of file\n\
                   diff --git a/p.png b/p.png\nBinary files a/p.png and b/p.png differ\n\
                   diff --git a/run b/run\nold mode 100644\nnew mode 100755\n";
        let got = patches(all);
        assert_eq!(got.len(), 3);
        let first = got[0].as_deref().unwrap();
        assert!(first.starts_with("@@ -1,2 +1,2 @@\n diff --git"), "{first}");
        assert!(first.ends_with("\\ No newline at end of file\n"));
        assert_eq!((got[1].as_deref(), got[2].as_deref()), (None, Some("")));
    }

    #[test]
    fn a_raw_list_with_a_renamed_file_and_odd_names_is_read() {
        let out = b":100644 100644 aa bb R096\0old name\0new\tname\0:000000 100755 00 cc A\0x\0";
        let got = raw(out);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].how, got[0].path.as_str()), ('R', "new\tname"));
        assert_eq!(got[0].was.as_deref(), Some("old name"));
        assert_eq!(
            (got[1].mode.as_str(), got[1].blob.as_str()),
            ("100755", "cc")
        );
    }
}
