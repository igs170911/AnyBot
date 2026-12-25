//! `list_dir`: the content of a folder, folders first.

use serde_json::{Value, json};

use super::{Files, arg_str, object, output, paths, suggest, words};
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};

/// Most entries listed.
const MAX_ENTRIES: usize = 2000;

pub fn schema() -> Value {
    object(
        &json!({ "path": { "type": "string", "description": "folder to list (default: the work folder)" } }),
        &[],
    )
}

pub fn run(files: Files, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match list(&files, &args, &ctx).await {
            Ok(t) => ToolOutput::ok(t),
            Err(e) => ToolOutput::error(e),
        }
    })
}

async fn list(files: &Files, args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let work = paths::ensure_work_dir(&ctx.db, ctx.bot_id, Some(ctx.thread_id)).await?;
    let path = paths::resolve(&work, arg_str(args, "path").unwrap_or("."))?;
    let name = paths::shown(&work, &path);
    if paths::is_private(&ctx.db, &path) {
        return Err(words::SAFE_HOME.to_owned());
    }
    let meta = tokio::fs::metadata(&path).await.map_err(|_| {
        suggest::not_found(&work, &path, &name, |p| {
            !files.hidden(&ctx.db, ctx.bot_id, p)
        })
    })?;
    if !meta.is_dir() {
        return Err(words::not_dir(&name));
    }
    let mut rd = tokio::fs::read_dir(&path)
        .await
        .map_err(|e| words::io_error(&name, &e.to_string()))?;
    let mut dirs = Vec::new();
    let mut plain = Vec::new();
    while let Ok(Some(e)) = rd.next_entry().await {
        if files.hidden(&ctx.db, ctx.bot_id, &e.path()) {
            continue;
        }
        let file = e.file_name().to_string_lossy().into_owned();
        // a link to a folder counts as a folder
        let md = tokio::fs::metadata(e.path()).await.ok();
        match md {
            Some(m) if m.is_dir() => dirs.push(format!("{file}/")),
            Some(m) => plain.push(format!("{file}  ({})", size(m.len()))),
            None => plain.push(file),
        }
    }
    dirs.sort();
    plain.sort();
    let all: Vec<String> = dirs.into_iter().chain(plain).collect();
    if all.is_empty() {
        return Ok(words::EMPTY_DIR.to_owned());
    }
    let mut out = all
        .iter()
        .take(MAX_ENTRIES)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    if all.len() > MAX_ENTRIES {
        out.push('\n');
        out.push_str(&words::cut_more(all.len() - MAX_ENTRIES));
    }
    Ok(output::for_model(&ctx.db, &out))
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
