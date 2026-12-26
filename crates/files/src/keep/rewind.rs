//! Putting a project's files back to a snapshot, all of them or some.

use std::collections::BTreeSet;

use super::KeepError;
use super::changes::between;
use super::git::Store;

/// What putting back did.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Back {
    /// The files put back, by path from the project.
    pub files: Vec<String>,
    /// Files that would have changed and were left as they are.
    pub left: Vec<String>,
    /// The snapshot of how it is now.
    pub after: String,
}

/// Make the project, which is as `now` says, as `then` says. The paths in `leave` stay as they
/// are. All or nothing: git refuses when a file changed since `now`, and then no file is touched.
pub(super) async fn back(
    store: &Store,
    now: &str,
    then: &str,
    leave: &BTreeSet<String>,
) -> Result<Back, KeepError> {
    let mut done = Back {
        after: now.to_owned(),
        ..Back::default()
    };
    let (mut gone, mut set) = (Vec::new(), Vec::new());
    for r in between(store, now, then, false).await? {
        let short = store.short(&r.path).to_owned();
        // a file the snapshot of now does not know of (too large, or ignored) is nobody's to write over
        let unknown = r.how == 'A'
            && std::fs::symlink_metadata(store.on_disk(&r.path)).is_ok_and(|m| !m.is_dir());
        if leave.contains(&short) || unknown {
            done.left.push(short);
            continue;
        }
        if r.how == 'D' {
            gone.extend(format!("0 {}\t{}\0", "0".repeat(r.blob.len()), r.path).into_bytes());
        } else {
            set.extend(format!("{} {}\t{}\0", r.mode, r.blob, r.path).into_bytes());
        }
        done.files.push(short);
    }
    if done.files.is_empty() {
        return Ok(done);
    }
    // what goes first: a file may take the place of a folder
    gone.extend(set);
    let draft = store.dir().join("index.draft");
    let _ = std::fs::remove_file(&draft);
    store.git(&["read-tree", now], None, Some(&draft)).await?;
    let args = ["update-index", "-z", "--add", "--replace", "--index-info"];
    store.git(&args, Some(gone), Some(&draft)).await?;
    let goal = store.tree_of(Some(&draft)).await?;
    let _ = std::fs::remove_file(&draft);
    // a file that takes the place of a folder would take what was to stay in it along
    for r in between(store, now, &goal, false).await? {
        if !done.files.iter().any(|f| f == store.short(&r.path)) {
            return Err(KeepError::InTheWay(store.short(&r.path).to_owned()));
        }
    }
    // A file saved again with the same bytes is not a changed one, but read-tree only looks at its time. What
    // really changed since `now` stays as the index has it (this then exits with 1), and read-tree refuses it.
    let _ = store
        .git(&["update-index", "-q", "--refresh"], None, None)
        .await;
    store
        .git(&["read-tree", "-m", "-u", now, &goal], None, None)
        .await?;
    done.after = goal;
    Ok(done)
}
