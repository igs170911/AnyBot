//! `read_file`: a text file with line numbers.

use serde_json::{Value, json};

use super::{Files, arg_str, object, output, paths, suggest, words};
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};

/// Biggest file read, in bytes.
const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// How much of the start is looked at for a NUL (a binary file).
const SNIFF: usize = 8000;
const DEFAULT_LINES: usize = 2000;

pub fn schema() -> Value {
    object(
        json!({
            "path": { "type": "string", "description": "file to read; relative to the work folder" },
            "offset": { "type": "integer", "description": "first line to read, from 1" },
            "limit": { "type": "integer", "description": "most lines to read (default 2000)" },
        }),
        &["path"],
    )
}

pub fn run(files: Files, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match read(&files, &args, &ctx).await {
            Ok(t) => ToolOutput::ok(t),
            Err(e) => ToolOutput::error(e),
        }
    })
}

async fn read(files: &Files, args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let raw = arg_str(args, "path").ok_or_else(|| words::need("path"))?;
    let work = paths::ensure_work_dir(&ctx.db, ctx.bot_id).await?;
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
    if meta.is_dir() {
        return Err(words::is_dir(&name));
    }
    if meta.len() > MAX_BYTES {
        return Err(words::too_big(
            meta.len().div_ceil(1024 * 1024),
            MAX_BYTES / (1024 * 1024),
        ));
    }
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|e| words::io_error(&name, &e.to_string()))?;
    if bytes[..bytes.len().min(SNIFF)].contains(&0) {
        return Err(words::NOT_TEXT.to_owned());
    }
    let text = String::from_utf8_lossy(&bytes);
    let from = args
        .get("offset")
        .and_then(Value::as_u64)
        .map_or(1, |n| usize::try_from(n.max(1)).unwrap_or(1));
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(DEFAULT_LINES, |n| {
            usize::try_from(n.max(1)).unwrap_or(DEFAULT_LINES)
        });
    let out = numbered(&text, from, limit);
    let out = files.mask(&ctx.db, &out).await;
    Ok(output::for_model(&ctx.db, &out))
}

/// `limit` lines of `text` from line `from` (1-based), each with its number.
fn numbered(text: &str, from: usize, limit: usize) -> String {
    let total = text.lines().count();
    if total == 0 {
        return words::EMPTY_FILE.to_owned();
    }
    let mut out = String::new();
    for (i, line) in text.lines().enumerate().skip(from - 1).take(limit) {
        out.push_str(&format!("{:>6}\t{line}\n", i + 1));
    }
    let last = from - 1 + limit;
    if total > last {
        out.push_str(&words::more_lines(total - last, last + 1));
    }
    out
}
