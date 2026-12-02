//! `edit_file`: replace one piece of text, or create or overwrite a file; keeps the old content and shows a diff.

use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use similar::{ChangeTag, TextDiff};

use super::{Files, arg_str, object, paths, suggest, words};

mod locate;
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};
use locate::{Located, line_of, locate};

/// Files this big or bigger are not kept before an edit.
const MAX_BACKUP: usize = 2 * 1024 * 1024;
/// Biggest file that is edited, in bytes.
const MAX_EDIT: u64 = 8 * 1024 * 1024;
const KEEP: Duration = Duration::from_secs(7 * 24 * 3600);
/// Longest diff put in the steps, in characters.
const MAX_DIFF: usize = 20_000;

pub fn schema() -> Value {
    object(
        json!({
            "path": { "type": "string", "description": "file to change; relative to the work folder" },
            "old_text": { "type": "string", "description": "text to replace, exactly once in the file; empty creates or overwrites" },
            "new_text": { "type": "string", "description": "text that takes its place" },
        }),
        &["path", "old_text", "new_text"],
    )
}

pub fn run(files: Files, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match edit(&files, &args, &ctx).await {
            Ok(o) => o,
            Err(e) => ToolOutput::error(e),
        }
    })
}

async fn edit(files: &Files, args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    let raw = arg_str(args, "path").ok_or_else(|| words::need("path"))?;
    let old_text = arg_str(args, "old_text").ok_or_else(|| words::need("old_text"))?;
    let new_text = arg_str(args, "new_text").ok_or_else(|| words::need("new_text"))?;
    let work = paths::ensure_work_dir(&ctx.db, ctx.bot_id).await?;
    let path = paths::resolve(&work, raw)?;
    let name = paths::shown(&work, &path);
    if paths::is_private(&ctx.db, &path) {
        return Err(words::SAFE_HOME.to_owned());
    }
    let before = read_old(&path, &name).await?;
    let (after, creating) = match &before {
        _ if old_text.is_empty() => (new_text.to_owned(), before.is_none()),
        None => {
            let shows = |p: &Path| !files.hidden(&ctx.db, ctx.bot_id, p);
            return Err(suggest::not_found(&work, &path, &name, shows));
        }
        Some(text) => (replace(text, old_text, new_text)?, false),
    };
    let old = before.unwrap_or_default();
    keep_old(&ctx.db, ctx.turn_id, &path, &old);
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| words::io_error(&name, &e.to_string()))?;
    }
    tokio::fs::write(&path, &after)
        .await
        .map_err(|e| words::io_error(&name, &e.to_string()))?;
    let (diff, added, removed) = diff_of(&name, &old, &after);
    let text = if creating {
        words::created(&name, after.lines().count())
    } else if old_text.is_empty() {
        words::overwritten(&name, added, removed)
    } else {
        words::edited(&name, added, removed)
    };
    let text = files.mask(&ctx.db, &text).await;
    let shown_diff: String = diff.chars().take(MAX_DIFF).collect();
    let detail = json!({
        "kind": "diff",
        "path": name,
        "created": creating,
        "added": added,
        "removed": removed,
        "diff": files.mask(&ctx.db, &shown_diff).await,
        "cut": diff.chars().count() > MAX_DIFF,
    });
    Ok(ToolOutput::ok(text).with_detail(detail))
}

/// `text` with `old` replaced by `new`, where it is exactly once.
fn replace(text: &str, old: &str, new: &str) -> Result<String, String> {
    match locate(text, old, new) {
        Located::Missing(near) => Err(words::text_not_found(
            near.as_ref().map(|(n, l)| (*n, l.as_str())),
        )),
        Located::Found { places, .. } if places.len() > 1 => {
            let lines: Vec<usize> = places.iter().map(|p| line_of(text, p.start)).collect();
            Err(words::many_found(places.len(), &lines))
        }
        Located::Found { places, new } => {
            let mut out = text.to_owned();
            for p in places.iter().rev() {
                out.replace_range(p.clone(), &new);
            }
            Ok(out)
        }
    }
}

/// The file's text, `None` if it does not exist.
async fn read_old(path: &Path, name: &str) -> Result<Option<String>, String> {
    let meta = match tokio::fs::metadata(path).await {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };
    if meta.is_dir() {
        return Err(words::is_dir(name));
    }
    if meta.len() > MAX_EDIT {
        return Err(words::too_big(
            meta.len().div_ceil(1024 * 1024),
            MAX_EDIT / (1024 * 1024),
        ));
    }
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|e| words::io_error(name, &e.to_string()))?;
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return Err(words::NOT_TEXT.to_owned());
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| words::NOT_TEXT.to_owned())
}

/// A unified diff of the change and how many lines it adds and removes.
fn diff_of(name: &str, old: &str, new: &str) -> (String, usize, usize) {
    let d = TextDiff::from_lines(old, new);
    let (mut added, mut removed) = (0, 0);
    for c in d.iter_all_changes() {
        match c.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => removed += 1,
            ChangeTag::Equal => {}
        }
    }
    let text = d
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{name}"), &format!("b/{name}"))
        .to_string();
    (text, added, removed)
}

/// Where the content of `path` from before this turn is kept.
fn backup_file(db: &anybot_store::Db, turn: i64, path: &Path) -> std::path::PathBuf {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    paths::data_dir(db)
        .join("file-backups")
        .join(turn.to_string())
        .join(format!("{:016x}", h.finish()))
}

/// Keep the content from before this turn's first change of the file
/// (FR-files-19): once per turn and file, not for big files, for 7 days.
fn keep_old(db: &anybot_store::Db, turn: i64, path: &Path, old: &str) {
    if old.len() >= MAX_BACKUP {
        return;
    }
    let file = backup_file(db, turn, path);
    if file.exists() {
        return;
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&file, old);
    let _ = std::fs::write(file.with_extension("path"), path.display().to_string());
    sweep(&paths::data_dir(db).join("file-backups"));
}

fn sweep(root: &Path) {
    let Ok(rd) = std::fs::read_dir(root) else {
        return;
    };
    for e in rd.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age > KEEP);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
pub(super) fn backup_path(db: &anybot_store::Db, turn: i64, path: &Path) -> std::path::PathBuf {
    backup_file(db, turn, path)
}
