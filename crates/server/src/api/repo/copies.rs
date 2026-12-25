//! Where the copies conversations have of their own are kept, and taking away those nobody needs.

use std::path::{Path, PathBuf};

use super::refused;
use crate::error::ApiError;
use crate::state::AppState;

/// A copy stays this long after its last conversation was deleted: that can be taken back.
const KEEP_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// A folder of AnyBot's in the person's home, beside the Bots' work folders.
pub(super) fn place(what: &str) -> Result<PathBuf, ApiError> {
    let home = std::env::home_dir().ok_or_else(ApiError::internal)?;
    Ok(home.join("AnyBot").join(what))
}

/// A copy of the project `dir` for one conversation: the folder it is to work in.
pub(in crate::api) async fn own_copy(dir: &str) -> Result<String, ApiError> {
    let made = anybot_files::repo::own_copy(Path::new(dir), &place("worktrees")?).await;
    let made = made.map_err(|e| refused(&e))?;
    Ok(made.dir.to_string_lossy().into_owned())
}

/// Take away the copies whose conversations are long deleted (INV-work-6): only those with nothing
/// uncommitted in them, and only those this AnyBot made.
pub(crate) async fn drop_left_copies(state: &AppState) {
    let before = anybot_memory::now_ms() - KEEP_MS;
    drop_before(state, before).await;
}

pub(super) async fn drop_before(state: &AppState, ms: i64) {
    let Ok(base) = place("worktrees") else { return };
    let base = std::fs::canonicalize(&base).unwrap_or(base);
    let left = match state.db().left_projects(ms).await {
        Ok(left) => left,
        Err(e) => {
            eprintln!("looking for copies of projects to take away failed: {e}");
            return;
        }
    };
    for dir in left {
        let dir = Path::new(&dir);
        if dir.starts_with(&base) && dir.is_dir() {
            anybot_files::repo::drop_copy(dir).await;
        }
    }
}
