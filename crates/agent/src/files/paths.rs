//! The work folder of a Bot and turning a path the model wrote into a real one.

use std::path::{Component, Path, PathBuf};

use anybot_store::{Db, ViewCtx};

use super::words;

/// The folder AnyBot keeps its own data in (the database sits in it).
pub fn data_dir(db: &Db) -> PathBuf {
    let dir = db.path().parent().unwrap_or_else(|| Path::new("."));
    real(dir)
}

fn home() -> Option<PathBuf> {
    std::env::home_dir()
}

/// A folder name made of the Bot's name.
fn folder_name(name: &str) -> String {
    let n: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_start_matches('.').to_owned();
    if n.is_empty() { "bot".to_owned() } else { n }
}

/// The Bot's work folder (FR-files-1): its `bot.work_dir` setting, or
/// `~/AnyBot/<name>`. Not created here.
pub async fn work_dir(db: &Db, bot_id: i64) -> Result<PathBuf, String> {
    let ctx = ViewCtx {
        bot: Some(bot_id),
        device: None,
    };
    let set = db
        .get_setting("bot.work_dir", ctx)
        .await
        .ok()
        .and_then(|(v, _)| v.as_str().map(|s| s.trim().to_owned()))
        .unwrap_or_default();
    if !set.is_empty() {
        return Ok(resolve(Path::new("/"), &set));
    }
    let bot = db.get_bot(bot_id).await.map_err(|e| e.to_string())?;
    let name = bot.map_or_else(|| "bot".to_owned(), |b| folder_name(&b.name));
    let home = home().ok_or_else(|| words::missing("~"))?;
    Ok(home.join("AnyBot").join(name))
}

/// [`work_dir`], created when it does not exist yet.
pub async fn ensure_work_dir(db: &Db, bot_id: i64) -> Result<PathBuf, String> {
    let dir = work_dir(db, bot_id).await?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| words::io_error(&dir.display().to_string(), &e.to_string()))?;
    Ok(real(&dir))
}

/// The real path of `raw` for this Bot (FR-files-20): `~` expanded, relative
/// to its work folder, `..` removed, links followed (as far as the path
/// exists). The permission gate looks at this, not at what the model wrote.
pub async fn resolve_path(db: &Db, bot_id: i64, raw: &str) -> Result<PathBuf, String> {
    let work = work_dir(db, bot_id).await?;
    Ok(resolve(&work, raw))
}

/// [`resolve_path`] with the work folder given.
pub fn resolve(work: &Path, raw: &str) -> PathBuf {
    let raw = raw.trim();
    let expanded = if raw == "~" {
        home().unwrap_or_default()
    } else if let Some(rest) = raw.strip_prefix("~/") {
        home().unwrap_or_default().join(rest)
    } else {
        PathBuf::from(raw)
    };
    let full = if expanded.is_absolute() {
        expanded
    } else {
        work.join(expanded)
    };
    real(&full)
}

/// `path` without `.` and `..`, links resolved up to the part that exists.
fn real(path: &Path) -> PathBuf {
    let mut flat = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                flat.pop();
            }
            Component::CurDir => {}
            other => flat.push(other.as_os_str()),
        }
    }
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = flat.clone();
    loop {
        if let Ok(mut c) = cur.canonicalize() {
            c.extend(tail.iter().rev());
            return c;
        }
        let (Some(name), Some(parent)) = (cur.file_name(), cur.parent()) else {
            return flat;
        };
        tail.push(name.to_owned());
        cur = parent.to_path_buf();
    }
}

/// Whether `path` is AnyBot's own data: its folder or a credentials file.
/// Search and listings never show these (the old app's P1).
pub fn is_private(db: &Db, path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name == "credentials.json" || name == "master.key" {
        return true;
    }
    path.starts_with(data_dir(db))
}

/// `path` as the model sees it: relative to the work folder when inside it.
pub fn shown(work: &Path, path: &Path) -> String {
    match path.strip_prefix(work) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".to_owned(),
        Ok(rel) => rel.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}
