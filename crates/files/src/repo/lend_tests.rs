//! A helper's copy starts as the project is, and what it changed comes back whole or not at all.

use std::collections::BTreeMap;
use std::path::Path;

use proptest::prelude::*;

use super::tests::{place, put, sh};
use super::{bring_back, lend};

/// What is in the project's files, and what git has of it: the branch, what is staged.
fn state(app: &Path) -> (BTreeMap<String, String>, String) {
    let out = sh(app, &["ls-files", "-z", "-co", "--exclude-standard"]);
    let read = |p: &str| std::fs::read_to_string(app.join(p)).ok();
    let files = out.split('\0').filter(|p| !p.is_empty());
    let files = files
        .filter_map(|p| Some((p.to_owned(), read(p)?)))
        .collect();
    let git = sh(app, &["rev-parse", "HEAD"]) + &sh(app, &["diff", "--cached"]);
    (files, git)
}

// INV-help-2
#[tokio::test]
async fn changes_come_back_uncommitted_and_the_copy_is_gone() {
    let (base, app) = place("lend-back");
    put(&app, "a.txt", "mine, not committed\n");
    put(&app, "new.txt", "new\n");
    sh(&app, &["add", "new.txt"]);
    let (_, git) = state(&app);
    let l = lend(&app, &base.join("copies")).await.unwrap();
    assert_eq!(
        state(&l.dir).0,
        state(&app).0,
        "it starts as the project is"
    );
    put(&l.dir, "web/b.txt", "helped\n");
    put(&l.dir, "deep/er.txt", "made\n");
    std::fs::remove_file(l.dir.join("new.txt")).unwrap();
    // the person goes on meanwhile, elsewhere
    put(&app, "c.txt", "meanwhile\n");
    let root = std::fs::canonicalize(&app).unwrap();
    let want = ["deep/er.txt", "new.txt", "web/b.txt"].map(|n| root.join(n));
    assert_eq!(bring_back(&l, &app).await.unwrap(), want);
    let (files, after) = state(&app);
    assert_eq!(files["web/b.txt"], "helped\n");
    assert_eq!(files["a.txt"], "mine, not committed\n");
    assert_eq!(files["c.txt"], "meanwhile\n");
    assert!(!files.contains_key("new.txt"));
    assert_eq!(after, git, "what was staged and the branch stay");
    assert!(!l.dir.exists());
    assert!(!sh(&app, &["branch", "--list"]).contains(&l.branch));
}

// INV-help-2
#[tokio::test]
async fn when_the_same_lines_changed_nothing_comes_back_and_the_copy_stays() {
    let (base, app) = place("lend-clash");
    let l = lend(&app, &base.join("copies")).await.unwrap();
    put(&l.dir, "a.txt", "theirs\n");
    put(&l.dir, "other.txt", "theirs\n");
    put(&app, "a.txt", "ours\n");
    let before = state(&app);
    assert!(bring_back(&l, &app).await.is_err());
    assert_eq!(state(&app), before);
    assert!(l.dir.join("other.txt").exists());
}

#[tokio::test]
async fn a_copy_nothing_was_changed_in_just_goes_and_a_commit_in_it_keeps_its_branch() {
    let (base, app) = place("lend-none");
    let l = lend(&app, &base.join("copies")).await.unwrap();
    assert!(bring_back(&l, &app).await.unwrap().is_empty());
    assert!(!l.dir.exists());
    let l = lend(&app, &base.join("copies")).await.unwrap();
    put(&l.dir, "a.txt", "done\n");
    sh(&l.dir, &["commit", "-qam", "x"]);
    assert_eq!(
        bring_back(&l, &app).await.unwrap(),
        [std::fs::canonicalize(&app).unwrap().join("a.txt")]
    );
    assert_eq!(state(&app).0["a.txt"], "done\n");
    assert!(sh(&app, &["branch", "--list"]).contains(&l.branch));
}

const FILES: [&str; 5] = ["a.txt", "web/b.txt", "new 新.txt", "*.txt", "x/y/z.bin"];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    // INV-help-2: whatever was changed before and by the helper, the project ends as the copy was
    #[test]
    fn the_project_ends_as_the_copy_was(
        before in prop::array::uniform5(prop::option::of("[a-c\r\n\0]{0,12}")),
        after in prop::array::uniform5(prop::option::of("[a-c\r\n\0]{0,12}")),
    ) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let (base, app) = place("prop-lend");
            let set = |dir: &Path, all: &[Option<String>; 5]| for (f, text) in FILES.iter().zip(all) {
                match text {
                    Some(t) => put(dir, f, t),
                    None => { let _ = std::fs::remove_file(dir.join(f)); }
                }
            };
            set(&app, &before);
            let git = state(&app).1;
            let l = lend(&app, &base.join("copies")).await.unwrap();
            set(&l.dir, &after);
            let want = state(&l.dir).0;
            bring_back(&l, &app).await.unwrap();
            assert_eq!(state(&app), (want, git));
        });
    }
}
