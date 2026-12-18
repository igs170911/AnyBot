//! `batch`: steps the Bot has already understood, done in one go (FR-scr-7).
//! No step may switch programs; every step may say what should be on the
//! screen afterwards; the first step that fails, does not show it, or leaves
//! another program in front stops the rest.

use std::time::Instant;

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::Value;

use crate::act::{step, text};
use crate::backend::Shot;
use crate::report::element_lines;
use crate::screen::{Screen, Seen};
use crate::words;

/// Most and fewest steps of one batch.
pub const STEPS: std::ops::RangeInclusive<usize> = 2..=16;

/// Words of a key combination that switch programs.
const SWITCHING: &[&str] = &["super", "meta", "win", "windows", "cmd", "command"];

/// Whether pressing `combo` could switch programs (alt+tab, super…).
pub fn switches_programs(combo: &str) -> bool {
    let low = combo.to_lowercase();
    let parts: Vec<&str> = low.split('+').map(str::trim).collect();
    parts.iter().any(|p| SWITCHING.contains(p))
        || (parts.contains(&"alt") && parts.iter().any(|p| matches!(*p, "tab" | "esc" | "escape")))
}

/// Why `step` may not be in a batch, if it may not.
fn banned(step: &Value) -> Option<&'static str> {
    match text(step, "action") {
        Some("open_app") => Some(words::BATCH_NO_APP),
        Some("batch" | "screenshot" | "zoom" | "wait" | "menu") => Some(words::BATCH_NESTED),
        Some("key") if text(step, "key").is_some_and(switches_programs) => {
            Some(words::BATCH_NO_APP)
        }
        _ => None,
    }
}

/// Whether `want` is on the screen: in the text or value of an element, or the window title.
pub(crate) fn shows(shot: &Shot, want: &str) -> bool {
    let want = want.to_lowercase();
    shot.front.title.to_lowercase().contains(&want)
        || shot.elements.iter().any(|e| {
            e.name.to_lowercase().contains(&want) || e.value.to_lowercase().contains(&want)
        })
}

/// Do the steps of `args.steps`. Each step is told the way a single action is, with what changed and its numbers; at
/// the end the program in front and the whole list of numbers, with the picture for a model that sees (#697).
pub(crate) async fn run(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<ToolOutput, String> {
    let steps = args
        .get("steps")
        .and_then(Value::as_array)
        .ok_or(words::NEED_STEPS)?;
    if !STEPS.contains(&steps.len()) {
        return Err(words::bad_steps(steps.len()));
    }
    if let Some(why) = steps.iter().find_map(banned) {
        return Err(why.to_owned());
    }
    let hint = s.make_way().await?;
    let began = Instant::now();
    let start = s.front().await?;
    let mut lines: Vec<String> = hint.map(str::to_owned).into_iter().collect();
    let mut last: Option<Seen> = None;
    let mut stopped = false;
    for (i, one) in steps.iter().enumerate() {
        let n = i + 1;
        // the person moved in since the first step went out: the rest was written for a screen that is not theirs now
        if i > 0 && s.person_since(began) {
            lines.push(words::batch_person(n));
            stopped = true;
            break;
        }
        let action = text(one, "action").unwrap_or_default();
        let what = match step(s, ctx, action, one).await {
            Ok(what) => what,
            // the wheel held back for doing nothing a moment ago is told, and the batch goes on (it only stops at a click,
            // typing or an opened program that did nothing)
            Err(why) if why == words::REPEAT_NO_EFFECT && !crate::idle::stops_batch(one) => {
                lines.push(words::step_ok(n, &why));
                continue;
            }
            Err(why) => {
                lines.push(words::step_failed(n, &why));
                stopped = true;
                break;
            }
        };
        let (mut told, seen) = s.after(ctx, what, one).await?;
        // the steps were written from one picture; what a step did itself is no reason to refuse the next (3a)
        s.note_given(ctx.bot_id, &seen.shot.frame);
        // the program in front and the list are told once, at the end
        told.before = None;
        told.now = None;
        told.list = None;
        lines.push(words::step_ok(n, &told.text()));
        stopped = told.failed() || (told.idle() && crate::idle::stops_batch(one));
        let now = seen.shot.front.program.clone();
        let want = text(one, "expect")
            .filter(|w| !shows(&seen.shot, w))
            .map(str::to_owned);
        last = Some(seen);
        if now != start.program {
            lines.push(words::batch_front(n, &start.program, &now));
            stopped = true;
        } else if let Some(w) = want {
            lines.push(words::expect_missing(n, &w));
            stopped = true;
        }
        if stopped {
            break;
        }
    }
    let seen = match last {
        Some(seen) => seen,
        None => s.look(ctx).await?,
    };
    let front = &seen.shot.front;
    lines.push(words::front_now(&front.program, &front.title));
    lines.push(element_lines(&seen));
    let mut out = ToolOutput::ok(lines.join("\n"));
    out.is_error = stopped;
    // the picture after the last step done, for a model that sees (#697)
    Ok(match crate::observe::picture(s, ctx, &seen).await {
        Some(d) => out.with_detail(d),
        None => out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-scr-7
    #[test]
    fn keys_that_switch_programs_are_found() {
        for k in [
            "alt+tab",
            "Alt+Tab",
            "super",
            "super+d",
            "cmd+tab",
            "ctrl+alt+esc",
            "meta+l",
            "win+r",
        ] {
            assert!(switches_programs(k), "{k}");
        }
        for k in [
            "ctrl+s",
            "Enter",
            "alt+f",
            "ctrl+tab",
            "shift+down",
            "ctrl+alt+t",
        ] {
            assert!(!switches_programs(k), "{k}");
        }
    }

    // FR-scr-7
    #[test]
    fn a_step_that_switches_programs_is_banned_and_nothing_else_is() {
        let ban = |v: Value| banned(&v).is_some();
        assert!(ban(serde_json::json!({"action": "open_app", "app": "x"})));
        assert!(ban(serde_json::json!({"action": "key", "key": "alt+tab"})));
        assert!(ban(serde_json::json!({"action": "batch"})));
        assert!(ban(serde_json::json!({"action": "screenshot"})));
        assert!(!ban(serde_json::json!({"action": "key", "key": "ctrl+s"})));
        assert!(!ban(serde_json::json!({"action": "click", "id": 1})));
    }
}
