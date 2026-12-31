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
    use crate::keys::{ALT, SUPER, parse_combo};
    // the way it is pressed counts, however it is written (`alt-tab`)
    if let Some(c) = parse_combo(combo) {
        let away = matches!(c.keysym, 0xff09 | 0xff1b);
        return c.mods & SUPER != 0 || c.keysym == 0xffeb || (c.mods & ALT != 0 && away);
    }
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

/// Where the steps of one batch come from: the whole list the call was written with, or (a call still being written,
/// `ctx.more`) one by one as the model finishes each.
enum Source {
    Fixed(std::vec::IntoIter<Value>),
    Live(anybot_tools::Items),
}

impl Source {
    /// The steps of `args`, checked as a whole before any is done; or the live ones.
    fn of(ctx: &ToolContext, args: &Value) -> Result<Self, String> {
        if let Some(more) = &ctx.more {
            return Ok(Self::Live(more.clone()));
        }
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
        Ok(Self::Fixed(steps.clone().into_iter()))
    }

    /// The next step; a step written live is taken the way the call is (a number written as text…), or what is wrong.
    async fn next(&mut self) -> Option<Result<Value, String>> {
        match self {
            Self::Fixed(it) => it.next().map(Ok),
            Self::Live(items) => {
                let item = items.next().await?;
                let whole = serde_json::json!({ "action": "batch", "steps": [item] });
                let whole = crate::tool::fit(whole).map(crate::act::keys_named_as_text);
                Some(whole.map(|mut v| v["steps"][0].take()))
            }
        }
    }

    fn live(&self) -> bool {
        matches!(self, Self::Live(_))
    }
}

/// What a batch has done so far.
struct Run<'a> {
    s: &'a Screen,
    ctx: &'a ToolContext,
    began: Instant,
    start: String,
    lines: Vec<String>,
    last: Option<Seen>,
    stopped: bool,
}

impl Run<'_> {
    /// Why the step the model has just written may not be done, for the steps that were not checked up front (a batch
    /// written live): the whole batch is checked first when it comes complete, this one is checked at its turn.
    fn refused(&self, i: usize, one: &Value) -> Option<String> {
        if i >= *STEPS.end() {
            return Some(words::BATCH_TOO_MANY.to_owned());
        }
        if let Some(why) = banned(one) {
            return Some(why.to_owned());
        }
        (crate::tool::names_a_number(one) && self.s.last_front(self.ctx.bot_id).is_none())
            .then(|| words::NO_LOOK_SHOWN.to_owned())
    }

    /// Do step `i`, telling how it went; `stopped` says the rest is not to be done.
    async fn step(&mut self, i: usize, one: &Value) -> Result<(), String> {
        let (s, ctx, n) = (self.s, self.ctx, i + 1);
        // the person moved in since the first step went out: the rest was written for a screen that is not theirs now
        if i > 0 && s.person_since(self.began) {
            self.lines.push(words::batch_person(n));
            self.stopped = true;
            return Ok(());
        }
        let action = text(one, "action").unwrap_or_default();
        let what = match step(s, ctx, action, one).await {
            Ok(what) => what,
            // the wheel held back for doing nothing a moment ago is told, and the batch goes on (it only stops at a click,
            // typing or an opened program that did nothing)
            Err(why) if why == words::REPEAT_NO_EFFECT && !crate::idle::stops_batch(one) => {
                self.lines.push(words::step_ok(n, &why));
                return Ok(());
            }
            Err(why) => {
                self.lines.push(words::step_failed(n, &why));
                self.stopped = true;
                return Ok(());
            }
        };
        let (mut told, mut seen) = s.after(ctx, what, one).await?;
        // the steps were written from one picture; what a step did itself is no reason to refuse the next (3a)
        s.note_given(ctx.bot_id, &seen.shot.frame);
        // the program in front and the list are told once, at the end
        told.before = None;
        told.now = None;
        told.list = None;
        self.lines.push(words::step_ok(n, &told.text()));
        let mut want = text(one, "expect").filter(|w| !shows(&seen.shot, w));
        // a page answers when it answers: what the step should bring is waited for, not looked for once
        if let Some(w) = want
            && !told.failed()
            && let Some(later) = crate::wait::shows_up(s, ctx, w).await?
        {
            seen = later;
            s.note_given(ctx.bot_id, &seen.shot.frame);
            want = None;
        }
        let came = text(one, "expect").is_some() && want.is_none();
        self.stopped = told.failed() || (told.idle() && !came && crate::idle::stops_batch(one));
        let now = seen.shot.front.program.clone();
        let want = want.map(str::to_owned);
        self.last = Some(seen);
        if now != self.start {
            self.lines.push(words::batch_front(n, &self.start, &now));
            self.stopped = true;
        } else if let Some(w) = want {
            self.lines.push(words::expect_missing(n, &w));
            self.stopped = true;
        }
        Ok(())
    }
}

/// Do the steps of `args.steps`, or those the model writes while the call is still being written (`ctx.more`). Each
/// step is told the way a single action is, with what changed and its numbers; at the end the program in front and the
/// whole list of numbers, with the picture for a model that sees (#697).
pub(crate) async fn run(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<ToolOutput, String> {
    let mut source = Source::of(ctx, args)?;
    let hint = s.make_way().await?;
    let start = s.front().await?.program;
    let mut run = Run {
        s,
        ctx,
        began: Instant::now(),
        start,
        lines: hint.map(str::to_owned).into_iter().collect(),
        last: None,
        stopped: false,
    };
    let mut done = 0;
    while let Some(next) = source.next().await {
        let n = done + 1;
        let one = match next {
            Ok(one) => one,
            Err(why) => {
                run.lines.push(words::step_failed(n, &why));
                run.stopped = true;
                break;
            }
        };
        if source.live() {
            // the user pressed stop: what was written is not done
            let why = if *ctx.stop.borrow() {
                Some(words::batch_stopped(n))
            } else {
                run.refused(done, &one)
                    .map(|why| words::step_failed(n, &why))
            };
            if let Some(line) = why {
                run.lines.push(line);
                run.stopped = true;
                break;
            }
        }
        run.step(done, &one).await?;
        done += 1;
        if run.stopped {
            break;
        }
    }
    if source.live() && done < *STEPS.start() && !run.stopped {
        run.lines.push(words::bad_steps(done));
        run.stopped = true;
    }
    run.finish(ctx).await
}

impl Run<'_> {
    /// The words at the end: the program in front, the numbers, and the picture after the last step done.
    async fn finish(self, ctx: &ToolContext) -> Result<ToolOutput, String> {
        let mut lines = self.lines;
        let seen = match self.last {
            Some(seen) => seen,
            None => match self.s.ask_look(ctx).await {
                Ok(()) => self.s.look(ctx).await?,
                Err(why) => {
                    lines.push(why);
                    return Ok(ToolOutput::error(lines.join("\n")));
                }
            },
        };
        let front = &seen.shot.front;
        lines.push(words::front_now(&front.program, &front.title));
        lines.push(element_lines(&seen));
        let mut out = ToolOutput::ok(lines.join("\n"));
        out.is_error = self.stopped;
        Ok(match crate::observe::picture(self.s, ctx, &seen).await {
            Some(d) => out.with_detail(d),
            None => out,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-scr-7
    #[test]
    fn a_step_says_what_to_expect_and_offers_nothing_a_batch_refuses() {
        let all = crate::schema();
        let step = &all["properties"]["steps"]["items"]["properties"];
        assert!(step["expect"]["description"].is_string());
        assert!(all["properties"]["expect"].is_null(), "only steps use it");
        assert!(step["show"].is_null(), "only a screenshot shows");
        for a in step["action"]["enum"].as_array().unwrap() {
            assert_eq!(banned(&serde_json::json!({ "action": a })), None, "{a}");
        }
        for f in step.as_object().unwrap().keys().filter(|f| *f != "expect") {
            assert!(all["properties"][f].is_object(), "{f} has its help above");
        }
    }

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
            "alt-tab",
            // written in a way no key is known by, but still meant to switch
            "super+左",
            "windows+箭頭",
            "alt+shift+tab+左",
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
            "alt+左邊",
            "左+tab",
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
