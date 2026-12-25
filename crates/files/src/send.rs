//! `send_file`: put a file (or a zipped folder) into the chat.

use std::path::Path;

use anybot_store::{NewFile, ViewCtx};
use serde_json::{Value, json};

use super::{Files, arg_str, object, paths, suggest, words, zip};
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};

/// The most a file may be unless the setting says otherwise, in MB.
const DEFAULT_MAX_MB: u64 = 50;

pub fn schema() -> Value {
    object(
        &json!({
            "path": { "type": "string", "description": "file or folder to hand over; relative to the work folder" },
            "machine": { "type": "string", "description": "machine the file is on (default host)" },
        }),
        &["path"],
    )
}

pub fn run(files: Files, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match send(&files, &args, &ctx).await {
            Ok(o) => o,
            Err(e) => ToolOutput::error(e),
        }
    })
}

/// `bytes` as `1.5 MB`.
fn human(bytes: i64) -> String {
    let b = bytes as f64;
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", b / 1024.0),
        _ => format!("{:.1} MB", b / 1_048_576.0),
    }
}

async fn max_bytes(ctx: &ToolContext) -> u64 {
    let c = ViewCtx {
        bot: None,
        device: None,
    };
    let mb = ctx
        .db
        .get_setting("files.max_mb", c)
        .await
        .ok()
        .and_then(|(v, _)| v.as_u64())
        .unwrap_or(DEFAULT_MAX_MB);
    mb * 1024 * 1024
}

fn too_big(bytes: u64, max: u64) -> String {
    words::file_too_big(bytes.div_ceil(1024 * 1024), max / (1024 * 1024))
}

/// Make the zip of a folder next to the stored files; its size is checked
/// before anything is written.
async fn zip_of(dir: &Path, ctx: &ToolContext, max: u64) -> Result<std::path::PathBuf, String> {
    let list =
        zip::walk(dir).map_err(|e| words::io_error(&dir.display().to_string(), &e.to_string()))?;
    let total: u64 = list.iter().map(|(_, n)| n).sum();
    if total > max {
        return Err(too_big(total, max));
    }
    let tmp_dir = ctx.db.files_folder();
    tokio::fs::create_dir_all(&tmp_dir)
        .await
        .map_err(|e| words::io_error("files", &e.to_string()))?;
    let dest = tmp_dir.join(format!(
        "tmp-zip-{}-{}",
        ctx.thread_id,
        ctx.call_id.replace('/', "_")
    ));
    let (root, out) = (dir.to_path_buf(), dest.clone());
    tokio::task::spawn_blocking(move || zip::write_zip(&root, &list, &out))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| words::io_error("zip", &e.to_string()))?;
    Ok(dest)
}

async fn send(files: &Files, args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    let raw = arg_str(args, "path").ok_or_else(|| words::need("path"))?;
    let machine = arg_str(args, "machine").unwrap_or("host");
    if machine != "host" {
        return Err(words::machine_offline(machine));
    }
    let work = paths::ensure_work_dir(&ctx.db, ctx.bot_id, Some(ctx.thread_id)).await?;
    let path = paths::resolve(&work, raw)?;
    let name = paths::shown(&work, &path);
    if paths::is_private(&ctx.db, &path) {
        return Err(words::SAFE_HOME.to_owned());
    }
    let meta = tokio::fs::metadata(&path).await.map_err(|_| {
        suggest::not_found(&work, &path, &name, |p| {
            !files.hidden(&ctx.db, ctx.bot_id, p)
        })
    })?;
    let max = max_bytes(ctx).await;
    let file_name = |ext: &str| {
        let base = path
            .file_name()
            .map_or_else(|| "file".to_owned(), |n| n.to_string_lossy().into_owned());
        format!("{base}{ext}")
    };
    let (src, shown, remove) = if meta.is_dir() {
        (zip_of(&path, ctx, max).await?, file_name(".zip"), true)
    } else if meta.len() > max {
        return Err(too_big(meta.len(), max));
    } else {
        // a document the Bot wrote goes out as the rules made it (FR-rule-13)
        super::document::fix_file(ctx, &work, &path).await;
        (path.clone(), file_name(""), false)
    };
    let new = NewFile {
        name: shown,
        bot_id: ctx.bot_id,
        thread_id: Some(ctx.thread_id),
        machine: machine.to_owned(),
    };
    let size = tokio::fs::metadata(&src).await.map_or(0, |m| m.len());
    if size > max {
        let _ = tokio::fs::remove_file(&src).await;
        return Err(too_big(size, max));
    }
    let row = ctx
        .db
        .import_file(src, new, remove)
        .await
        .map_err(|e| words::io_error(&name, &e.to_string()))?;
    let detail = json!({ "kind": "file", "file": {
        "id": row.id, "name": row.name, "bytes": row.bytes, "mime": row.mime,
        "kind": row.kind, "sha256": row.sha256,
    } });
    Ok(ToolOutput::ok(words::sent(&row.name, &human(row.bytes))).with_detail(detail))
}

#[cfg(test)]
#[path = "send_tests.rs"]
mod tests;
