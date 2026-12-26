//! `shell`: a command through `/bin/sh -c`, moved to the background when it takes long.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anybot_store::Use;
use serde_json::{Value, json};
use tokio::sync::watch;

use super::jobs::{Guard, Job, MAX_BACKGROUND, Screen};
use super::{Files, SandboxCall, arg_str, env, object, output, paths, precheck, pty, words};

mod pipe;
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};
use pipe::start_pipe;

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
        &json!({
            "command": { "type": "string", "description": words::SHELL_LINE },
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

/// The program and arguments that run the command line `run`.
#[cfg(not(windows))]
fn line_argv(run: &str) -> Vec<String> {
    vec!["/bin/sh".into(), "-c".into(), run.to_owned()]
}

/// The program and arguments that run the command line `run`: its output is UTF-8, and it ends with the
/// code of the last program (PowerShell itself only says 0 or 1).
#[cfg(windows)]
fn line_argv(run: &str) -> Vec<String> {
    let line = format!(
        "[Console]::OutputEncoding = [Text.Encoding]::UTF8\n{run}\n$ok = $?; \
         if ($LASTEXITCODE) {{ exit $LASTEXITCODE }}; if (-not $ok) {{ exit 1 }}"
    );
    let mut argv: Vec<String> = ["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive"]
        .map(String::from)
        .into();
    argv.extend(["-ExecutionPolicy".into(), "Bypass".into()]);
    argv.extend(["-Command".into(), line]);
    argv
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
    let (run, mut env) = match &files.vault {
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
    // the skills' Python packages, when installed (FR-set-33)
    env.extend(std::env::home_dir().and_then(|h| env::python_path(&h)));
    let call = SandboxCall {
        bot_id: ctx.bot_id,
        work_dir: work,
        output: "",
    };
    let argv = if ctx.permit.is_boxed() {
        // nobody was asked about it, so without the box it does not run
        let boxed = files.sandbox.boxed(&call, line_argv(&run));
        boxed.ok_or_else(|| words::NO_BOX.to_owned())?
    } else {
        files.sandbox.wrap(&call, line_argv(&run))
    };
    Ok(Prepared {
        argv,
        display: command.to_owned(),
        env,
    })
}

async fn shell(files: Files, args: Value, mut ctx: ToolContext) -> ToolOutput {
    let command = arg_str(&args, "command").unwrap_or_default();
    if let Some(why) = precheck::refuse(command, &precheck::Me::current()) {
        return ToolOutput::error(why);
    }
    let work = match paths::ensure_work_dir(&ctx.db, ctx.bot_id, Some(ctx.thread_id)).await {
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

/// What a command prints when the box kept it from something: a file outside the project, or the network.
const BOX_REFUSED: [&str; 11] = [
    "Permission denied",
    "Operation not permitted",
    "PermissionError",
    "EACCES",
    "EPERM",
    "resolve host",
    "ENOTFOUND",
    "EAI_AGAIN",
    "name resolution",
    "Name or service not known",
    "socket",
];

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
    if ctx.permit.is_boxed() {
        if code != 0 && BOX_REFUSED.iter().any(|s| text.contains(s)) {
            text.push('\n');
            text.push_str(words::BOXED);
        }
    // Landlock refuses with EACCES, sandbox-exec (macOS) with EPERM
    } else if (text.contains("Permission denied") || text.contains("Operation not permitted"))
        && let Some(rule) = files.sandbox.blame(&call)
    {
        text.push('\n');
        text.push_str(&words::sandbox_denied(&rule));
    }
    if text.contains("(-1743)") {
        text.push('\n');
        text.push_str(words::AUTOMATION_DENIED);
    }
    if wants_window(&text, code) {
        text.push('\n');
        text.push_str(words::NO_WINDOW);
    }
    output::for_model(&ctx.db, &text)
}

/// The typical output of a desktop program that was started without a display.
fn wants_window(text: &str, code: i32) -> bool {
    const NO_DISPLAY: [&str; 5] = [
        "cannot open display",
        "Cannot open display",
        "Failed to connect to the X server",
        "Failed to connect to Wayland display",
        "could not connect to display",
    ];
    NO_DISPLAY.iter().any(|s| text.contains(s))
        || (code == 134 && text.contains("Gtk") && text.contains("assert"))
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
                let out = ToolOutput {
                    text,
                    is_error: code != 0,
                    detail: None,
                    error_kind: None,
                };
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
    super::announce::background(files.vault.clone(), job, ctx).await;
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
            error_kind: None,
        });
    }
    if files.jobs.running_in_background(ctx.bot_id) >= MAX_BACKGROUND {
        job.kill();
        return Done::Result(ToolOutput::error(words::background_full(MAX_BACKGROUND)));
    }
    files.jobs.move_to_background(job);
    super::announce::background(files.vault.clone(), job, ctx).await;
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

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
