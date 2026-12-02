//! The work folder of a Bot and turning a path the model wrote into a real
//! one, with the resolver the permission gate uses ([`anybot_tools::paths`]),
//! so the gate judges the very file the tool opens.

use std::path::{Path, PathBuf};

use anybot_store::Db;
use anybot_tools::paths::{self as shared, CASE_INSENSITIVE_FS, real_path};

use super::words;

/// The folder AnyBot keeps its own data in (the database sits in it).
pub fn data_dir(db: &Db) -> PathBuf {
    shared::data_dir(db)
}

fn home() -> Result<PathBuf, String> {
    std::env::home_dir().ok_or_else(|| words::missing("~"))
}

/// The Bot's work folder (FR-files-1): its `bot.work_dir` setting, or
/// `~/AnyBot/<name>`. Not created here.
pub async fn work_dir(db: &Db, bot_id: i64) -> Result<PathBuf, String> {
    Ok(shared::work_dir(db, bot_id, &home()?).await)
}

/// [`work_dir`], created when it does not exist yet.
pub async fn ensure_work_dir(db: &Db, bot_id: i64) -> Result<PathBuf, String> {
    let dir = work_dir(db, bot_id).await?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| words::io_error(&dir.display().to_string(), &e.to_string()))?;
    Ok(real_path(&dir.to_string_lossy(), &dir, &dir))
}

/// The real path of `raw` for this Bot (FR-files-20): `~` expanded, relative
/// to its work folder, links followed and `..` removed the way the system
/// does. The permission gate looks at the same path.
pub async fn resolve_path(db: &Db, bot_id: i64, raw: &str) -> Result<PathBuf, String> {
    let work = work_dir(db, bot_id).await?;
    resolve(&work, raw)
}

/// [`resolve_path`] with the work folder given.
pub fn resolve(work: &Path, raw: &str) -> Result<PathBuf, String> {
    Ok(real_path(raw, &home()?, work))
}

/// Whether `path` is AnyBot's own data: its folder or a credentials file.
/// No file tool reads, changes, lists or searches these (the old app's P1).
pub fn is_private(db: &Db, path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let name = name.to_lowercase();
    if name == "credentials.json" || name == "master.key" {
        return true;
    }
    shared::inside(path, &data_dir(db), CASE_INSENSITIVE_FS)
}

/// `path` as the model sees it: relative to the work folder when inside it.
pub fn shown(work: &Path, path: &Path) -> String {
    match path.strip_prefix(work) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".to_owned(),
        Ok(rel) => rel.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}
