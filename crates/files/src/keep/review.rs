//! `/review`: the tools a Bot reads the changes of its conversation with and marks what is wrong
//! in them, and the marks the page shows on the lines (INV-review-2).

use std::sync::Arc;

use anybot_tools::{BoxFuture, Hide, Tool, ToolContext, ToolOutput};
use serde::Serialize;
use serde_json::{Value, json};

use super::{Changed, Changes, KeepError, Keeper, Since, body, text};
use crate::words::need;
use crate::{object, output, paths};

mod lines;
#[cfg(test)]
mod tests;
mod words;

use lines::{Line, Side, lines};

const STARTED: &str = "review.started";
const MARK: &str = "review.mark";
const DROPPED: &str = "review.dropped";
/// Longest text of a mark, in characters.
const MAX_TEXT: usize = 600;
/// Marks of one review, at most.
const MAX_MARKS: usize = 50;
/// Line numbers named when a mark missed.
const NAMED: usize = 40;

/// Something wrong at one line of the changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewMark {
    /// The event that says so.
    pub seq: u64,
    /// The file, from the project folder.
    pub path: String,
    /// The line is one that is gone: `no` counts in the file as it was.
    pub gone: bool,
    /// Its number.
    pub no: u32,
    /// What the line said.
    pub code: String,
    /// What is wrong, and what to do.
    pub text: String,
}

impl Keeper {
    /// The tools of a review. What `hide` hides from a Bot is not in the changes it reads either.
    pub fn review_tools(&self, hide: Arc<dyn Hide>) -> Vec<Arc<dyn Tool>> {
        let seen = Seen {
            keeper: self.clone(),
            hide,
        };
        vec![
            Arc::new(ReadChanges(seen.clone())),
            Arc::new(MarkChange(seen)),
        ]
    }

    /// What the last review of the conversation marked and the person has not put away, in the
    /// order it was marked; of two marks on one line only the later one.
    pub async fn review(&self, thread: i64) -> Result<Vec<ReviewMark>, KeepError> {
        let of = |kind, from| self.db.thread_events_of_kind(thread, kind, from, u64::MAX);
        let Some(began) = of(STARTED, 0).await?.last().map(|e| e.seq) else {
            return Ok(Vec::new());
        };
        let gone: Vec<u64> = of(DROPPED, began)
            .await?
            .iter()
            .filter_map(|e| body(e)["mark"].as_u64())
            .collect();
        let mut out: Vec<ReviewMark> = Vec::new();
        for e in of(MARK, began).await? {
            let b = body(&e);
            let mark = ReviewMark {
                seq: e.seq,
                path: text(&b, "path").unwrap_or_default(),
                gone: b["gone"] == true,
                no: b["no"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(0),
                code: text(&b, "code").unwrap_or_default(),
                text: text(&b, "text").unwrap_or_default(),
            };
            out.retain(|m| (&m.path, m.gone, m.no) != (&mark.path, mark.gone, mark.no));
            out.push(mark);
        }
        out.retain(|m| !gone.contains(&m.seq));
        Ok(out)
    }

    /// The person put the mark `seq` away.
    pub async fn drop_mark(&self, thread: i64, seq: u64) -> Result<(), KeepError> {
        if self.review(thread).await?.iter().any(|m| m.seq == seq) {
            self.write(thread, DROPPED, json!({ "mark": seq })).await?;
        }
        Ok(())
    }
}

/// The changes as a Bot may see them.
#[derive(Clone)]
struct Seen {
    keeper: Keeper,
    hide: Arc<dyn Hide>,
}

impl Seen {
    /// What the conversation changed, without the files the Bot may not read (by the name a file has
    /// now or the one it had).
    async fn changes(&self, ctx: &ToolContext) -> Result<Changes, KeepError> {
        let mut all = self.keeper.changes(ctx.thread_id, Since::Start).await?;
        let dir = anybot_tools::paths::project_dir(&ctx.db, Some(ctx.thread_id)).await;
        let dir = dir.ok_or(KeepError::NoProject)?;
        let hidden = |name: &str| {
            let at = dir.join(name);
            paths::is_private(&ctx.db, &at) || self.hide.hidden(ctx.bot_id, &at)
        };
        all.files
            .retain(|f| !hidden(&f.path) && !f.was.as_deref().is_some_and(hidden));
        Ok(all)
    }
}

/// `read_changes`: the lines the conversation changed.
struct ReadChanges(Seen);

/// `mark_change`: something is wrong at a line of them.
struct MarkChange(Seen);

fn failed(e: &KeepError) -> ToolOutput {
    match e {
        // no turn before this one changed anything
        KeepError::NotKept => ToolOutput::ok(words::NO_CHANGES),
        _ => ToolOutput::error(words::changes_unread(&format!("{} {}", e.code(), e.why()))),
    }
}

/// The file the model means by `path`.
fn file<'a>(all: &'a Changes, path: &str) -> Option<&'a Changed> {
    let path = path.trim().trim_start_matches("./");
    all.files.iter().find(|f| f.path == path)
}

fn unknown(all: &Changes, path: &str) -> ToolOutput {
    let names: Vec<&str> = all
        .files
        .iter()
        .take(NAMED)
        .map(|f| f.path.as_str())
        .collect();
    ToolOutput::error(words::not_changed(path, &names))
}

/// One file's change as the model reads it: every line with its number.
fn shown(f: &Changed) -> String {
    let was = f.was.as_deref().map(|w| format!(" (was {w})"));
    let head = format!(
        "## {}{} {} +{} -{}",
        f.path,
        was.unwrap_or_default(),
        f.how,
        f.added,
        f.removed
    );
    let Some(patch) = &f.patch else {
        return format!("{head}\n{}", words::CHANGE_NOT_SHOWN);
    };
    let mut out = head;
    for l in lines(patch) {
        out.push('\n');
        out.push_str(&match l.side {
            Side::Gap => "   ⋯".to_owned(),
            Side::Same => format!("{:>5}   {}", l.no, l.text),
            Side::New => format!("{:>5} + {}", l.no, l.text),
            Side::Old => format!("{:>5} - {}", l.no, l.text),
        });
    }
    out
}

impl Tool for ReadChanges {
    fn name(&self) -> &str {
        "read_changes"
    }
    fn description(&self) -> &str {
        words::READ_CHANGES
    }
    fn schema(&self) -> Value {
        object(
            &json!({ "path": { "type": "string", "description": words::READ_CHANGES_PATH } }),
            &[],
        )
    }
    fn kind(&self) -> Option<&'static str> {
        Some("read")
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let all = match self.0.changes(&ctx).await {
                Ok(c) if c.files.is_empty() => return ToolOutput::ok(words::NO_CHANGES),
                Ok(c) => c,
                Err(e) => return failed(&e),
            };
            let said = match args["path"].as_str().filter(|p| !p.trim().is_empty()) {
                Some(path) => match file(&all, path) {
                    Some(f) => shown(f),
                    None => return unknown(&all, path),
                },
                None => {
                    let parts: Vec<String> = all.files.iter().map(shown).collect();
                    format!("{}\n\n{}", words::changed_files(&all), parts.join("\n\n"))
                }
            };
            ToolOutput::ok(output::for_model(&ctx.db, &said))
        })
    }
}

/// The line `no` of `patch`, on the side the model means.
fn line_at(patch: &str, no: u32, gone: bool) -> Option<Line<'_>> {
    lines(patch).into_iter().find(|l| {
        l.no == no
            && match l.side {
                Side::Gap => false,
                Side::Old => gone,
                Side::Same | Side::New => !gone,
            }
    })
}

/// The numbers a mark may name.
fn numbers(patch: &str, gone: bool) -> Vec<u32> {
    let side = if gone { Side::Old } else { Side::New };
    let all = lines(patch).into_iter().filter(|l| l.side == side);
    all.map(|l| l.no).take(NAMED).collect()
}

impl Tool for MarkChange {
    fn name(&self) -> &str {
        "mark_change"
    }
    fn description(&self) -> &str {
        words::MARK_CHANGE
    }
    fn schema(&self) -> Value {
        object(
            &json!({
                "path": { "type": "string" },
                "line": { "type": "integer", "description": words::MARK_LINE },
                "gone": { "type": "boolean", "description": words::MARK_GONE },
                "text": { "type": "string", "description": words::MARK_TEXT },
            }),
            &["path", "line", "text"],
        )
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let said = args["text"].as_str().unwrap_or_default().trim();
            let no = args["line"].as_u64().and_then(|n| u32::try_from(n).ok());
            let (Some(no), false) = (no, said.is_empty()) else {
                return ToolOutput::error(need("line, text"));
            };
            let path = args["path"].as_str().unwrap_or_default();
            let gone = args["gone"] == true;
            let all = match self.0.changes(&ctx).await {
                Ok(c) => c,
                Err(e) => return failed(&e),
            };
            let Some(f) = file(&all, path) else {
                return unknown(&all, path);
            };
            let patch = f.patch.as_deref().unwrap_or_default();
            let Some(line) = line_at(patch, no, gone) else {
                let near = numbers(patch, gone);
                return ToolOutput::error(words::no_such_line(&f.path, no, &near));
            };
            match self.0.keeper.review(ctx.thread_id).await {
                Ok(m) if m.len() >= MAX_MARKS => {
                    return ToolOutput::error(words::MARKS_FULL);
                }
                Ok(_) => {}
                Err(e) => return failed(&e),
            }
            let text: String = said.chars().take(MAX_TEXT).collect();
            let mark = json!({
                "path": f.path, "gone": gone, "no": no, "code": line.text, "text": text,
            });
            match ctx.emit(MARK, &mark).await {
                Ok(_) => ToolOutput::ok(words::MARKED),
                Err(e) => ToolOutput::error(words::changes_unread(&e.to_string())),
            }
        })
    }
}
