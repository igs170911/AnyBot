//! What to say when a path is not there (#291): the names in the nearest
//! folder that does exist most like the one asked for, and the work folder
//! relative paths start from.

use std::path::Path;

use super::words;

/// Most names looked at in one folder.
const MAX_ENTRIES: usize = 5000;
/// How many alike names are offered.
const OFFERED: usize = 3;

/// Steps to turn `a` into `b` (one letter added, removed or changed each).
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb))
                .min(row[j] + 1)
                .min(here + 1);
            prev = here;
        }
    }
    row[b.len()]
}

/// The names of `names` most like `want` (ignoring case), best first.
pub(super) fn alike(want: &str, names: &[String]) -> Vec<String> {
    let w = want.to_lowercase();
    let stem = |s: &str| s.split('.').next().unwrap_or(s).to_owned();
    let mut scored: Vec<(usize, &String)> = names
        .iter()
        .filter_map(|n| {
            let l = n.to_lowercase();
            let d = distance(&w, &l);
            let close = d <= (w.chars().count() / 3).max(2)
                || (!stem(&w).is_empty() && stem(&l) == stem(&w))
                || (w.chars().count() >= 3 && (l.contains(&w) || w.contains(&l)));
            close.then_some((d, n))
        })
        .collect();
    scored.sort();
    scored
        .into_iter()
        .take(OFFERED)
        .map(|(_, n)| n.clone())
        .collect()
}

fn names_in(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .take(MAX_ENTRIES)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// 「`shown` is not there」, with names like it from the nearest folder that
/// exists (only those `shows` lets the Bot see), and the work folder.
pub fn not_found(work: &Path, path: &Path, shown: &str, shows: impl Fn(&Path) -> bool) -> String {
    let mut missing = path;
    let mut parent = path.parent();
    while let Some(dir) = parent {
        if dir.is_dir() {
            break;
        }
        missing = dir;
        parent = dir.parent();
    }
    let want = missing
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let offered: Vec<String> = parent
        .map(|dir| {
            let names: Vec<String> = names_in(dir)
                .into_iter()
                .filter(|n| shows(&dir.join(n)))
                .collect();
            alike(&want, &names)
                .into_iter()
                .map(|n| super::paths::shown(work, &dir.join(n)))
                .collect()
        })
        .unwrap_or_default();
    words::not_found(shown, &offered, &work.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn distance_counts_letters() {
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("", "ab"), 2);
        assert_eq!(distance("同", "同"), 0);
    }

    #[test]
    fn alike_names_come_best_first_and_at_most_three() {
        let all = names(&[
            "README.md",
            "readme.txt",
            "main.rs",
            "Cargo.toml",
            "reader.rs",
            "src",
        ]);
        assert_eq!(alike("readme.md", &all), ["README.md", "readme.txt"]);
        assert_eq!(alike("mian.rs", &all), ["main.rs"]);
        assert!(alike("zzzzzz", &all).is_empty());
        let many = names(&["a1", "a2", "a3", "a4"]);
        assert_eq!(alike("a", &many).len(), 3);
    }

    #[test]
    fn a_missing_file_offers_its_neighbours_and_the_work_folder() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/agent-tests")
            .join(format!("suggest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/notes.txt"), "").unwrap();
        let text = not_found(&root, &root.join("docs/note.txt"), "docs/note.txt", |_| {
            true
        });
        let hidden = not_found(&root, &root.join("docs/note.txt"), "docs/note.txt", |_| {
            false
        });
        assert!(!hidden.contains("notes.txt"), "{hidden}");
        assert!(
            text.contains("docs/note.txt") && text.contains("docs/notes.txt"),
            "{text}"
        );
        assert!(text.contains(&root.display().to_string()), "{text}");
        let deep = not_found(&root, &root.join("doc/x/y.txt"), "doc/x/y.txt", |_| true);
        assert!(deep.contains("docs"), "{deep}");
    }
}
