//! `shell`: a command through `/bin/sh -c`, moved to the background when it takes long.

use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use anybot_store::Use;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::watch;

use super::jobs::{Guard, Job, MAX_BACKGROUND, OutBuf, Screen};
use super::{Files, SandboxCall, arg_str, env, object, output, paths, pty, words};
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};

const DEFAULT_TIMEOUT_S: u64 = 30;
const MAX_TIMEOUT_S: u64 = 600;
/// How long a terminal may take to show something before the call returns.
const SETTLE: Duration = Duration::from_secs(4);
/// Live output shown in the steps, in characters.
const LIVE_CHARS: usize = 4000;
/// Live updates sent at the quick pace before it slows down.
const QUICK_UPDATES: u32 = 30;

pub fn schema() -> Value {
    object(
        json!({
            "command": { "type": "string", "description": "command line for /bin/sh -c; {{secret:name}} is filled in at run time" },
            "timeout": { "type": "integer", "description": "seconds before it moves to the background (default 30, at most 600)" },
            "interactive": { "type": "boolean", "description": "run in a virtual terminal (ssh, installers that ask)" },
            "env": { "type": "array", "items": { "type": "string" }, "description": "names of command keys to put in the environment" },
        }),
        &["command"],
    )
}

pub fn run(files: Files, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move { shell(files, args, ctx).await })
}

/// The command to run, what may be shown of it, and the secrets it gets in
/// its environment (never in its arguments, which `ps` shows to anyone).
struct Prepared {
    argv: Vec<String>,
    display: String,
    env: Vec<(String, String)>,
}

impl Drop for Prepared {
    /// The secret values are wiped once the command has started (NFR-sec-2).
    fn drop(&mut self) {
        for (_, value) in &mut self.env {
            zeroize::Zeroize::zeroize(value);
        }
    }
}

async fn prepare(
    files: &Files,
    args: &Value,
    ctx: &ToolContext,
    work: &Path,
) -> Result<Prepared, String> {
    let command = arg_str(args, "command").ok_or_else(|| words::need("command"))?;
    let names: Vec<String> = args
        .get("env")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let (run, env) = match &files.vault {
        Some(v) => {
            let using = Use {
                bot_id: ctx.bot_id,
                purpose: command,
                approved_by: "gate",
            };
            let mut r = v
                .resolve_command(&ctx.db, command, &names, using)
                .await
                .map_err(|e| words::secret_error(&e.to_string()))?;
            (std::mem::take(&mut r.command), std::mem::take(&mut r.env))
        }
        None => (command.to_owned(), Vec::new()),
    };
    let call = SandboxCall {
        bot_id: ctx.bot_id,
        work_dir: work,
        output: "",
    };
    let argv = files
        .sandbox
        .wrap(&call, vec!["/bin/sh".into(), "-c".into(), run]);
    Ok(Prepared {
        argv,
        display: command.to_owned(),
        env,
    })
}

async fn shell(files: Files, args: Value, mut ctx: ToolContext) -> ToolOutput {
    let work = match paths::ensure_work_dir(&ctx.db, ctx.bot_id).await {
        Ok(w) => w,
        Err(e) => return ToolOutput::error(e),
    };
    let p = match prepare(&files, &args, &ctx, &work).await {
        Ok(p) => p,
        Err(e) => return ToolOutput::error(e),
    };
    let secs = args
        .get("timeout")
        .and_then(Value::as_u64)
        .map_or(DEFAULT_TIMEOUT_S, |s| s.clamp(1, MAX_TIMEOUT_S));
    let interactive = args.get("interactive").and_then(Value::as_bool) == Some(true);
    let strip = env::stripped(&ctx.db).await;
    let id = files.jobs.next_id(ctx.bot_id);
    let started = if interactive {
        start_pty(id, &ctx, &p, &work, &strip)
    } else {
        start_pipe(id, &ctx, &p, &work, &strip)
    };
    let job = match started {
        Ok(j) => j,
        Err(e) => return ToolOutput::error(words::spawn_failed(&e)),
    };
    files.jobs.add(job.clone());
    super::watch::track(files.watchdog.as_deref(), &ctx, &job).await;
    let mut guard = Guard::new(job.clone(), files.jobs.clone());
    let out = if interactive {
        interactive_result(&files, &mut ctx, &job, &work).await
    } else {
        pipe_result(&files, &mut ctx, &job, &work, secs).await
    };
    match out {
        Done::Result(o) => {
            files.jobs.remove(&job);
            guard.disarm();
            o
        }
        Done::Background(o) => {
            guard.disarm();
            o
        }
        Done::Stopped => ToolOutput::error(words::STOPPED),
    }
}

/// How a call ended.
enum Done {
    /// The command is over (or killed): this is what to say.
    Result(ToolOutput),
    /// The command goes on in the background.
    Background(ToolOutput),
    /// The user pressed stop; the guard ends the command.
    Stopped,
}

/// The text of a command that ended, the way the model gets it (FR-files-8).
pub async fn ended_text(
    files: &Files,
    ctx: &ToolContext,
    work: &Path,
    code: i32,
    raw: &str,
) -> String {
    let body = files.mask(&ctx.db, raw).await;
    let mut text = if code != 0 {
        format!("{}\n{body}", words::exit_code(code))
    } else if body.trim().is_empty() {
        words::NO_OUTPUT.to_owned()
    } else {
        body
    };
    let call = SandboxCall {
        bot_id: ctx.bot_id,
        work_dir: work,
        output: &text,
    };
    if text.contains("Permission denied")
        && let Some(rule) = files.sandbox.blame(&call)
    {
        text.push('\n');
        text.push_str(&words::sandbox_denied(&rule));
    }
    output::for_model(&ctx.db, &text)
}

async fn pipe_result(
    files: &Files,
    ctx: &mut ToolContext,
    job: &Arc<Job>,
    work: &Path,
    secs: u64,
) -> Done {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    let mut exit = job.exit.clone();
    let mut tick = tokio::time::interval(Duration::from_millis(300));
    let (mut sent, mut updates) = (0usize, 0u32);
    loop {
        tokio::select! {
            code = ended(&mut exit) => {
                let text = ended_text(files, ctx, work, code, &job.text()).await;
                let out = ToolOutput { text, is_error: code != 0, detail: None };
                return Done::Result(out);
            }
            () = tokio::time::sleep_until(deadline) => return timed_out(files, ctx, job, work, secs).await,
            () = ctx.cancelled() => return Done::Stopped,
            _ = tick.tick() => {
                let now = job.text();
                if now.len() != sent {
                    sent = now.len();
                    let tail = tail_chars(&now, LIVE_CHARS);
                    ctx.progress(&files.mask(&ctx.db, &tail).await).await;
                    updates += 1;
                    if updates == QUICK_UPDATES {
                        tick = tokio::time::interval(Duration::from_secs(3));
                    }
                }
            }
        }
    }
}

/// The command did not end in time: background it, or stop it when there is no room.
async fn timed_out(
    files: &Files,
    ctx: &ToolContext,
    job: &Arc<Job>,
    work: &Path,
    secs: u64,
) -> Done {
    let so_far = files.mask(&ctx.db, &job.text()).await;
    if files.jobs.running_in_background(ctx.bot_id) >= MAX_BACKGROUND {
        job.kill();
        let text = format!("{so_far}\n{}", words::timed_out_full(secs, MAX_BACKGROUND));
        return Done::Result(ToolOutput::error(output::for_model(&ctx.db, &text)));
    }
    let _ = work;
    files.jobs.move_to_background(job);
    super::announce::background(job, ctx);
    let text = format!("{}\n{so_far}", words::moved_to_background(job.id, secs));
    Done::Background(ToolOutput::ok(output::for_model(&ctx.db, &text)))
}

async fn interactive_result(
    files: &Files,
    ctx: &mut ToolContext,
    job: &Arc<Job>,
    work: &Path,
) -> Done {
    if super::terminal::settle(job, ctx, SETTLE).await {
        return Done::Stopped;
    }
    if let Some(code) = job.exit_code() {
        let text = ended_text(files, ctx, work, code, &job.text()).await;
        return Done::Result(ToolOutput {
            text,
            is_error: code != 0,
            detail: None,
        });
    }
    if files.jobs.running_in_background(ctx.bot_id) >= MAX_BACKGROUND {
        job.kill();
        return Done::Result(ToolOutput::error(words::background_full(MAX_BACKGROUND)));
    }
    files.jobs.move_to_background(job);
    super::announce::background(job, ctx);
    let screen = files.mask(&ctx.db, &job.text()).await;
    let text = format!("{}\n{screen}", words::terminal_opened(job.id));
    Done::Background(ToolOutput::ok(text))
}

/// Wait for the exit code (`-1` if the command's watcher is gone).
async fn ended(rx: &mut watch::Receiver<Option<i32>>) -> i32 {
    match rx.wait_for(Option::is_some).await {
        Ok(c) => (*c).unwrap_or(-1),
        Err(_) => -1,
    }
}

fn tail_chars(text: &str, n: usize) -> String {
    let total = text.chars().count();
    text.chars().skip(total.saturating_sub(n)).collect()
}

fn start_pty(
    id: u32,
    ctx: &ToolContext,
    p: &Prepared,
    work: &Path,
    strip: &[String],
) -> Result<Arc<Job>, String> {
    let s = pty::spawn(&p.argv, work, strip, &p.env)?;
    Ok(Arc::new(Job::new(
        id,
        ctx.bot_id,
        p.display.clone(),
        Screen::Pty(s.pty),
        s.pgid,
        s.exit,
    )))
}

fn start_pipe(
    id: u32,
    ctx: &ToolContext,
    p: &Prepared,
    work: &Path,
    strip: &[String],
) -> Result<Arc<Job>, String> {
    let (program, rest) = p.argv.split_first().ok_or("no command")?;
    let mut cmd = Command::new(program);
    cmd.args(rest)
        .current_dir(work)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    for name in strip {
        cmd.env_remove(name);
    }
    cmd.envs(p.env.iter().map(|(k, v)| (k, v)));
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let pgid = child.id().and_then(|p| i32::try_from(p).ok()).unwrap_or(0);
    let (tx, rx) = watch::channel(None);
    let job = Arc::new(Job::new(
        id,
        ctx.bot_id,
        p.display.clone(),
        Screen::Pipe(OutBuf::default()),
        pgid,
        rx,
    ));
    let out = child
        .stdout
        .take()
        .map(|s| tokio::spawn(pump(s, job.clone())));
    let err = child
        .stderr
        .take()
        .map(|s| tokio::spawn(pump(s, job.clone())));
    let j = job.clone();
    tokio::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code()).unwrap_or(-1);
        // a program that left a child holding the pipe must not hold us
        for h in [out, err].into_iter().flatten() {
            let _ = tokio::time::timeout(Duration::from_millis(300), h).await;
        }
        tx.send_replace(Some(code));
        j.mark_finished();
    });
    Ok(job)
}

/// Copy what the command writes into its buffer.
async fn pump<R: AsyncRead + Unpin>(mut r: R, job: Arc<Job>) {
    let Screen::Pipe(buf) = &job.screen else {
        return;
    };
    let mut chunk = [0u8; 8192];
    let mut pending: Vec<u8> = Vec::new();
    while let Ok(n) = r.read(&mut chunk).await {
        if n == 0 {
            break;
        }
        pending.extend_from_slice(&chunk[..n]);
        buf.push(&take_text(&mut pending));
    }
    if !pending.is_empty() {
        buf.push(&String::from_utf8_lossy(&pending));
    }
}

/// The text at the start of `bytes`, which keeps a character cut in half.
fn take_text(bytes: &mut Vec<u8>) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(bytes) {
            Ok(s) => {
                out.push_str(s);
                bytes.clear();
                return out;
            }
            Err(e) => {
                let valid = e.valid_up_to();
                out.push_str(&String::from_utf8_lossy(&bytes[..valid]));
                match e.error_len() {
                    Some(n) => {
                        out.push('\u{FFFD}');
                        bytes.drain(..valid + n);
                    }
                    None => {
                        bytes.drain(..valid);
                        return out;
                    }
                }
            }
        }
    }
}
