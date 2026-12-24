//! `wait` (OLD AnyBot's `wait_for`, #585): look until a text shows up on the screen, or goes away, instead of taking
//! screenshot after screenshot while a page loads. Answers like an action: what came and went, with numbers.

use std::time::{Duration, Instant};

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::Value;

use crate::act::{int, text};
use crate::batch::shows;
use crate::screen::Screen;
use crate::words;

/// Longest and default wait, in seconds.
const MAX_SECS: i64 = 60;
const DEFAULT_SECS: i64 = 10;
/// How often the screen is looked at meanwhile.
const EVERY: Duration = Duration::from_millis(400);

/// The look on which `want` shows, waited for as long as a step's answer may take; `None` when it does not come (or the
/// user pressed stop).
pub(crate) async fn shows_up(
    s: &Screen,
    ctx: &ToolContext,
    want: &str,
) -> Result<Option<crate::screen::Seen>, String> {
    let end = Instant::now() + s.answer_wait();
    while Instant::now() < end && !*ctx.stop.borrow() {
        tokio::time::sleep(EVERY.min(s.answer_wait())).await;
        let mut shot = s.shot().await?;
        s.mask_shot(ctx, &mut shot).await;
        if shows(&shot, want) {
            return Ok(Some(s.see(ctx, shot).await));
        }
    }
    Ok(None)
}

/// Wait for `args.text` to show, or `args.gone` to go.
pub(crate) async fn run(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<ToolOutput, String> {
    let (want, gone) = match (text(args, "text"), text(args, "gone")) {
        (Some(t), _) => (t.to_owned(), false),
        (None, Some(g)) => (g.to_owned(), true),
        (None, None) => return Err(words::NEED_WAIT.to_owned()),
    };
    let secs = int(args, "timeout")
        .unwrap_or(DEFAULT_SECS)
        .clamp(1, MAX_SECS)
        .unsigned_abs();
    s.ask_look(ctx).await?;
    let started = Instant::now();
    let end = started + Duration::from_secs(secs);
    let mut stop = ctx.stop.clone();
    let found = loop {
        if *stop.borrow() {
            return Err(words::stopped());
        }
        // looked at without telling the Bot's table: the changes are told against what it knew before the wait
        let mut shot = s.shot().await?;
        s.mask_shot(ctx, &mut shot).await;
        if shows(&shot, &want) != gone {
            break true;
        }
        if Instant::now() >= end {
            break false;
        }
        tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => return Err(words::stopped()),
            () = tokio::time::sleep(EVERY) => {}
        }
    };
    s.ask_look(ctx).await?;
    let what = if found {
        words::waited(&want, gone, started.elapsed().as_millis())
    } else {
        words::wait_timeout(&want, gone, secs)
    };
    // told like an action, from the look after it, against what the Bot knew before the wait
    let (o, seen) = s.after(ctx, what, &Value::Null).await?;
    let mut out = crate::observe::answer(s, ctx, o, &seen).await;
    out.is_error = !found;
    Ok(out)
}
