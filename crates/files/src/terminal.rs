//! `terminal`: look at, type into, press keys in, or stop a background command or virtual terminal.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::jobs::{Job, Screen};
use super::{Files, arg_str, object, output, words};
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};

const DEFAULT_WAIT_S: u64 = 4;
const MAX_WAIT_S: u64 = 120;
/// How long the screen must stay the same to count as settled.
const QUIET: Duration = Duration::from_millis(400);

pub fn schema() -> Value {
    object(
        &json!({
            "id": { "type": "integer", "description": "number of the background command or terminal" },
            "action": { "type": "string", "enum": ["screen", "type", "key", "stop", "list"] },
            "text": { "type": "string", "description": "for type; a newline is Enter" },
            "key": { "type": "string", "description": "for key: Enter, Tab, Esc, Up, Down, Left, Right, Backspace, Ctrl-C ..." },
            "wait": { "type": "integer", "description": "seconds to wait for the screen to settle (default 4, at most 120)" },
        }),
        &[],
    )
}

pub fn run(files: Files, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move { terminal(files, args, ctx).await })
}

async fn terminal(files: Files, args: Value, mut ctx: ToolContext) -> ToolOutput {
    let action = arg_str(&args, "action").unwrap_or("screen");
    if action == "list" {
        return list(&files, &ctx);
    }
    if !["screen", "type", "key", "stop"].contains(&action) {
        return ToolOutput::error(words::bad_action(action));
    }
    let Some(id) = args
        .get("id")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
    else {
        return ToolOutput::error(words::need("id"));
    };
    let Some(job) = files.jobs.get(ctx.bot_id, id) else {
        return ToolOutput::error(words::no_job(id));
    };
    let explicit_wait = args
        .get("wait")
        .and_then(Value::as_u64)
        .map(|s| s.clamp(1, MAX_WAIT_S));
    let wait = explicit_wait.unwrap_or(DEFAULT_WAIT_S);
    let typed = match action {
        "type" => type_text(&job, arg_str(&args, "text").unwrap_or_default()),
        "key" => press(&job, arg_str(&args, "key").unwrap_or_default()),
        "stop" => return stop(&files, &ctx, &job).await,
        _ => Ok(()),
    };
    if let Err(e) = typed {
        return ToolOutput::error(e);
    }
    let stopped = if action == "screen" {
        match explicit_wait {
            Some(secs) => wait_for_change_or_end(&job, &mut ctx, Duration::from_secs(secs)).await,
            None => false,
        }
    } else {
        settle(&job, &mut ctx, Duration::from_secs(wait)).await
    };
    if stopped {
        return ToolOutput::error(words::STOPPED);
    }
    let text = files.mask(&ctx.db, &job.text()).await;
    let state = job
        .exit_code()
        .map_or_else(|| words::still_running(id), |c| words::finished_with(id, c));
    let text = if text.trim().is_empty() {
        state
    } else {
        format!("{text}\n{state}")
    };
    ToolOutput::ok(output::for_model(&ctx.db, &text))
}

fn list(files: &Files, ctx: &ToolContext) -> ToolOutput {
    let jobs = files.jobs.list(ctx.bot_id);
    if jobs.is_empty() {
        return ToolOutput::ok(words::no_jobs());
    }
    let lines: Vec<String> = jobs
        .iter()
        .map(|j| {
            let state = if j.exit_code().is_none() {
                words::STATE_RUNNING
            } else {
                words::STATE_DONE
            };
            words::job_line(j.id, state, &j.command)
        })
        .collect();
    ToolOutput::ok(lines.join("\n"))
}

async fn stop(files: &Files, ctx: &ToolContext, job: &Arc<Job>) -> ToolOutput {
    job.mark_stopped("bot");
    job.kill();
    // the group is gone within 2 seconds (FR-files-4)
    job.wait_end(Duration::from_secs(2)).await;
    let text = files.mask(&ctx.db, &job.text()).await;
    files.jobs.remove(job);
    ToolOutput::ok(format!("{}\n{text}", words::stopped_job(job.id)))
}

fn type_text(job: &Job, text: &str) -> Result<(), String> {
    let Screen::Pty(p) = &job.screen else {
        return Err(words::not_terminal(job.id));
    };
    let bytes = text.replace("\r\n", "\n").replace('\n', "\r");
    p.send(bytes.as_bytes())
        .map_err(|e| words::io_error("", &e.to_string()))
}

fn press(job: &Job, key: &str) -> Result<(), String> {
    let Screen::Pty(p) = &job.screen else {
        return Err(words::not_terminal(job.id));
    };
    let bytes = key_bytes(key).ok_or_else(|| words::bad_key(key))?;
    p.send(&bytes)
        .map_err(|e| words::io_error("", &e.to_string()))
}

/// The bytes a terminal gets for a named key.
fn key_bytes(key: &str) -> Option<Vec<u8>> {
    let lower = key.trim().to_lowercase();
    let fixed: &[u8] = match lower.as_str() {
        "enter" | "return" => b"\r",
        "tab" => b"\t",
        "esc" | "escape" => b"\x1b",
        "space" => b" ",
        "backspace" => b"\x7f",
        "delete" | "del" => b"\x1b[3~",
        "up" => b"\x1b[A",
        "down" => b"\x1b[B",
        "right" => b"\x1b[C",
        "left" => b"\x1b[D",
        "home" => b"\x1b[H",
        "end" => b"\x1b[F",
        "pageup" => b"\x1b[5~",
        "pagedown" => b"\x1b[6~",
        _ => {
            let letter = lower
                .strip_prefix("ctrl-")
                .or_else(|| lower.strip_prefix("ctrl+"))?;
            let c = letter
                .chars()
                .next()
                .filter(|c| c.is_ascii_lowercase() && letter.len() == 1)?;
            return Some(vec![c as u8 - b'a' + 1]);
        }
    };
    Some(fixed.to_vec())
}

/// Wait until the screen has not changed for a moment, the command ended, or
/// `max` passed. `true` when the user pressed stop meanwhile.
pub async fn settle(job: &Job, ctx: &mut ToolContext, max: Duration) -> bool {
    let end = tokio::time::Instant::now() + max;
    let mut last = job.text();
    let mut since = tokio::time::Instant::now();
    loop {
        if job.exit_code().is_some() || tokio::time::Instant::now() >= end {
            return false;
        }
        tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(50)) => {}
            () = ctx.cancelled() => return true,
        }
        let now = job.text();
        if now != last {
            last = now;
            since = tokio::time::Instant::now();
        } else if since.elapsed() >= QUIET {
            return false;
        }
    }
}

/// Wait for a background command to either finish or produce new output (and let
/// that burst settle), up to `max`. `true` when the user pressed stop meanwhile.
pub async fn wait_for_change_or_end(job: &Job, ctx: &mut ToolContext, max: Duration) -> bool {
    let end = tokio::time::Instant::now() + max;
    let start = job.text();
    let mut exit = job.exit.clone();
    loop {
        if job.exit_code().is_some() || tokio::time::Instant::now() >= end {
            return false;
        }
        if job.text() != start {
            let left = end.saturating_duration_since(tokio::time::Instant::now());
            return settle(job, ctx, left).await;
        }
        let step = Duration::from_millis(50)
            .min(end.saturating_duration_since(tokio::time::Instant::now()));
        tokio::select! {
            _ = exit.wait_for(Option::is_some) => return false,
            () = tokio::time::sleep(step) => {}
            () = ctx.cancelled() => return true,
        }
    }
}

#[cfg(test)]
#[path = "terminal_tests.rs"]
mod tests;
