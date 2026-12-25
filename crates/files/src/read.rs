//! `read_file`: a text file with line numbers.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Files, arg_str, object, output, paths, suggest, words};
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};

/// Biggest file read, in bytes.
const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// How much of the start is looked at for a NUL (a binary file).
const SNIFF: usize = 8000;
const DEFAULT_LINES: usize = 2000;

pub fn schema() -> Value {
    object(
        &json!({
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
            Ok((t, detail)) => ToolOutput::ok(t).with_detail(detail),
            Err(e) => ToolOutput::error(e),
        }
    })
}

async fn read(files: &Files, args: &Value, ctx: &ToolContext) -> Result<(String, Value), String> {
    let raw = arg_str(args, "path").ok_or_else(|| words::need("path"))?;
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
    let (out, whole) = window(&text, from, limit, output::MAX_CHARS - NOTE_ROOM);
    let out = files.mask(&ctx.db, &out).await;
    let shown = output::for_model(&ctx.db, &out);
    // a read that shows part of the file, or whose output was cut, cannot check an edit (INV-tool-4)
    let partial = !whole || shown != out;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    Ok((shown, json!({ "sha256": digest, "truncated": partial })))
}

/// Room kept under the cut for the note and for masked secrets.
const NOTE_ROOM: usize = 1000;

/// `limit` lines of `text` from line `from` (1-based), each with its number,
/// as many whole lines as fit in `budget` characters; the last line says how to
/// read on. Also whether every line of the file is in it.
fn window(text: &str, from: usize, limit: usize, budget: usize) -> (String, bool) {
    let total = text.lines().count();
    if total == 0 {
        return (words::EMPTY_FILE.to_owned(), from == 1);
    }
    if from > total {
        return (words::past_end(total), false);
    }
    let (mut out, mut used, mut last) = (String::new(), 0usize, from - 1);
    for (i, line) in text.lines().enumerate().skip(from - 1).take(limit) {
        let row = format!("{:>6}\t{line}\n", i + 1);
        let n = row.chars().count();
        if used + n > budget {
            if last == from - 1 {
                // one line longer than all the room: its start, cut
                let head: String = row.chars().take(budget).collect();
                out.push_str(&head);
                out.push_str(&words::line_cut(i + 1));
                last = i + 1;
            }
            break;
        }
        out.push_str(&row);
        used += n;
        last = i + 1;
    }
    if last < total {
        out.push_str(&words::more_lines(total, from, last));
    }
    (out, from == 1 && last == total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(text: &str, from: usize, limit: usize) -> String {
        window(text, from, limit, output::MAX_CHARS - NOTE_ROOM).0
    }

    fn numbered_within(text: &str, from: usize, limit: usize, budget: usize) -> String {
        window(text, from, limit, budget).0
    }

    #[test]
    fn a_short_file_is_shown_whole() {
        assert_eq!(numbered("a\nb\n", 1, 10,), "     1\ta\n     2\tb\n");
        assert_eq!(numbered("", 1, 10), words::EMPTY_FILE);
    }

    // INV-tool-6
    #[test]
    fn a_read_that_shows_part_of_the_file_is_partial() {
        assert!(window("a\nb\n", 1, 10, 1000).1, "the whole file");
        assert!(!window("a\nb\nc\n", 1, 2, 1000).1, "the limit cut it");
        assert!(!window("a\nb\nc\n", 2, 10, 1000).1, "from line 2");
        assert!(!window("a\nb\nccccc\n", 1, 10, 6).1, "the budget cut it");
        assert!(!window("a\nb\n", 3, 10, 1000).1, "past the end");
    }

    #[test]
    fn the_limit_cuts_at_a_line_and_says_where_to_go_on() {
        let out = numbered("a\nb\nc\n", 1, 2);
        assert!(out.ends_with(&words::more_lines(3, 1, 2)), "{out}");
        assert!(out.contains("offset=3"), "{out}");
    }

    #[test]
    fn too_many_characters_cut_at_a_whole_line() {
        let text: String = (1..=100).map(|n| format!("{n:04}\n")).collect();
        // each row is 6 + 1 + 4 + 1 = 12 characters
        let out = numbered_within(&text, 1, 2000, 12 * 10 + 5);
        assert!(
            out.contains("    10\t0010\n") && !out.contains("0011"),
            "{out}"
        );
        assert!(out.contains("offset=11") && out.contains("100"), "{out}");
        let on = numbered_within(&text, 11, 2000, 12 * 10 + 5);
        assert!(on.starts_with("    11\t0011\n"), "{on}");
    }

    #[test]
    fn one_huge_line_is_cut_and_reading_goes_on_after_it() {
        let text = format!("{}\nnext\n", "x".repeat(500));
        let out = numbered_within(&text, 1, 2000, 100);
        assert!(
            out.contains(&words::line_cut(1)) && out.contains("offset=2"),
            "{out}"
        );
    }

    #[test]
    fn reading_past_the_end_says_how_long_the_file_is() {
        assert_eq!(numbered("a\n", 5, 10), words::past_end(1));
    }
}
