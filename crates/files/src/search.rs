//! `search`: look for text in files with the ripgrep libraries.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use grep_regex::RegexMatcherBuilder;
use grep_searcher::sinks::UTF8;
use grep_searcher::{BinaryDetection, SearcherBuilder};
use ignore::overrides::OverrideBuilder;
use ignore::{WalkBuilder, WalkState};
use serde_json::{Value, json};

use super::{Files, arg_str, object, output, paths, suggest, words};
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};

/// Most lines given back.
const MAX_LINES: usize = 2000;
/// Longest time one search may take, in seconds.
const TIMEOUT_S: u64 = 25;
/// Longest line shown, in characters.
const MAX_LINE_CHARS: usize = 400;
/// Biggest file looked into, in bytes.
const MAX_FILE: u64 = 8 * 1024 * 1024;

pub fn schema() -> Value {
    object(
        &json!({
            "pattern": { "type": "string", "description": "regular expression to look for" },
            "path": { "type": "string", "description": "folder or file to search (default: the work folder)" },
            "glob": { "type": "string", "description": "only files matching this glob, e.g. *.rs" },
            "ignore_case": { "type": "boolean" },
        }),
        &["pattern"],
    )
}

pub fn run(files: Files, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match search(&files, &args, &ctx).await {
            Ok(t) => ToolOutput::ok(t),
            Err(e) => ToolOutput::error(e),
        }
    })
}

/// What one search looks for and where.
struct Query {
    pattern: String,
    root: PathBuf,
    glob: Option<String>,
    ignore_case: bool,
}

/// What a search found.
struct Found {
    lines: Vec<String>,
    capped: bool,
    timed_out: bool,
}

/// Stops the search when the call is dropped.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

async fn search(files: &Files, args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let pattern = arg_str(args, "pattern").ok_or_else(|| words::need("pattern"))?;
    let work = paths::ensure_work_dir(&ctx.db, ctx.bot_id, Some(ctx.thread_id)).await?;
    let root = paths::resolve(&work, arg_str(args, "path").unwrap_or("."))?;
    if paths::is_private(&ctx.db, &root) {
        return Err(words::SAFE_HOME.to_owned());
    }
    if !root.exists() {
        return Err(suggest::not_found(
            &work,
            &root,
            &paths::shown(&work, &root),
            |p| !files.hidden(&ctx.db, ctx.bot_id, p),
        ));
    }
    let q = Query {
        pattern: pattern.to_owned(),
        root,
        glob: arg_str(args, "glob").map(str::to_owned),
        ignore_case: args.get("ignore_case").and_then(Value::as_bool) == Some(true),
    };
    let stop = Arc::new(AtomicBool::new(false));
    let _guard = StopOnDrop(stop.clone());
    let (db, bot, f2, w2) = (ctx.db.clone(), ctx.bot_id, files.clone(), work.clone());
    let hide = move |p: &Path| f2.hidden(&db, bot, p);
    let found = tokio::task::spawn_blocking(move || walk(&q, &w2, &hide, &stop))
        .await
        .map_err(|e| e.to_string())??;
    let mut out = if found.lines.is_empty() {
        words::NO_MATCH.to_owned()
    } else {
        found.lines.join("\n")
    };
    if found.capped {
        out.push('\n');
        out.push_str(&words::search_cut(MAX_LINES));
    }
    if found.timed_out {
        out.push('\n');
        out.push_str(&words::search_timeout(TIMEOUT_S));
    }
    let out = files.mask(&ctx.db, &out).await;
    Ok(output::for_model(&ctx.db, &out))
}

/// Walk `q.root` on several threads and collect the matching lines.
fn walk(
    q: &Query,
    work: &Path,
    hide: &(dyn Fn(&Path) -> bool + Sync),
    stop: &AtomicBool,
) -> Result<Found, String> {
    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(q.ignore_case)
        .build(&q.pattern)
        .map_err(|e| words::bad_pattern(&e.to_string()))?;
    let mut builder = WalkBuilder::new(&q.root);
    builder
        .hidden(false)
        .max_filesize(Some(MAX_FILE))
        .threads(std::thread::available_parallelism().map_or(4, |n| n.get().min(8)));
    if let Some(g) = &q.glob {
        let mut o = OverrideBuilder::new(&q.root);
        o.add(g).map_err(|e| words::bad_pattern(&e.to_string()))?;
        builder.overrides(o.build().map_err(|e| words::bad_pattern(&e.to_string()))?);
    }
    builder.filter_entry(|e| e.file_name() != ".git");
    let deadline = Instant::now() + Duration::from_secs(TIMEOUT_S);
    let hits: Mutex<Vec<(PathBuf, u64, String)>> = Mutex::default();
    let count = AtomicUsize::new(0);
    let timed_out = AtomicBool::new(false);
    builder.build_parallel().run(|| {
        let mut searcher = SearcherBuilder::new()
            .binary_detection(BinaryDetection::quit(0))
            .line_number(true)
            .build();
        let (matcher, hits, count, timed_out) = (&matcher, &hits, &count, &timed_out);
        Box::new(move |entry| {
            if stop.load(Ordering::Relaxed) || count.load(Ordering::Relaxed) > MAX_LINES {
                return WalkState::Quit;
            }
            if Instant::now() > deadline {
                timed_out.store(true, Ordering::Relaxed);
                return WalkState::Quit;
            }
            let Ok(entry) = entry else {
                return WalkState::Continue;
            };
            let path = entry.path();
            if hide(path) {
                return WalkState::Skip;
            }
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                return WalkState::Continue;
            }
            let mut mine = Vec::new();
            let _ = searcher.search_path(
                matcher,
                path,
                UTF8(|n, line| {
                    mine.push((n, clip_line(line)));
                    Ok(count.fetch_add(1, Ordering::Relaxed) < MAX_LINES)
                }),
            );
            if !mine.is_empty() {
                let mut h = hits
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                h.extend(mine.into_iter().map(|(n, l)| (path.to_path_buf(), n, l)));
            }
            WalkState::Continue
        })
    });
    let mut all = hits
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    all.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    let capped = all.len() > MAX_LINES;
    let lines = all
        .into_iter()
        .take(MAX_LINES)
        .map(|(p, n, l)| format!("{}:{n}:{l}", paths::shown(work, &p)))
        .collect();
    Ok(Found {
        lines,
        capped,
        timed_out: timed_out.load(Ordering::Relaxed),
    })
}

fn clip_line(line: &str) -> String {
    let line = line.trim_end_matches(['\n', '\r']);
    if line.chars().count() <= MAX_LINE_CHARS {
        return line.to_owned();
    }
    let cut: String = line.chars().take(MAX_LINE_CHARS).collect();
    format!("{cut}…")
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
