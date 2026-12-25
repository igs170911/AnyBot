//! Whatever is changed, staged and named: a commit holds the named files and no others.

use std::collections::BTreeSet;

use proptest::prelude::*;

use super::Repo;
use super::tests::{place, put, sh};

/// What happens to one file before the commit.
#[derive(Debug, Clone, Copy)]
struct Fate {
    /// 0: nothing, 1: written, 2: deleted.
    done: u8,
    staged: bool,
    named: bool,
}

fn fate() -> impl Strategy<Value = Fate> {
    (0..3_u8, any::<bool>(), any::<bool>()).prop_map(|(done, staged, named)| Fate {
        done,
        staged,
        named,
    })
}

/// Two files git knows, one it does not, and one whose name looks like a pattern.
const FILES: [&str; 4] = ["a.txt", "web/b.txt", "new 新.txt", "*.txt"];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    // INV-work-5
    #[test]
    fn a_commit_holds_the_named_files_and_what_was_staged_stays_staged(fates in prop::array::uniform4(fate())) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let (_, app) = place("prop-commit");
            let (mut want, mut staged) = (BTreeSet::new(), BTreeSet::new());
            for (path, f) in FILES.iter().zip(&fates) {
                let known = app.join(path).exists();
                match f.done {
                    1 => put(&app, path, "changed\n"),
                    2 if known => std::fs::remove_file(app.join(path)).unwrap(),
                    _ => continue,
                }
                if f.staged {
                    sh(&app, &["--literal-pathspecs", "add", "-A", "--", path]);
                }
                if f.named {
                    want.insert((*path).to_owned());
                } else if f.staged {
                    staged.insert((*path).to_owned());
                }
            }
            let names: Vec<String> = FILES.iter().zip(&fates).filter(|(_, f)| f.named)
                .map(|(p, _)| (*p).to_owned()).collect();
            let done = Repo::of(&app).await.unwrap().commit("x", &names).await;
            assert_eq!(done.is_ok(), !want.is_empty(), "{done:?}");
            let set = |out: String| -> BTreeSet<String> {
                out.split('\0').filter(|s| !s.is_empty()).map(str::to_owned).collect()
            };
            if done.is_ok() {
                let args = ["show", "--format=", "--name-only", "--no-renames", "-z", "HEAD"];
                assert_eq!(set(sh(&app, &args)), want);
            }
            let args = ["diff", "--cached", "--name-only", "--no-renames", "-z"];
            assert_eq!(set(sh(&app, &args)), staged);
        });
    }
}
