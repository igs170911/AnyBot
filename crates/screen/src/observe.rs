//! What a step on the screen answers (#697, OLD AnyBot's `observe`): its words, and for a model that sees pictures the
//! look after it as a picture with the numbers drawn on, with the whole numbered list. The look is the one the step
//! already took once the screen settled: nothing is captured again. A model that cannot see keeps the words alone.

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::Value;

use crate::frame::shown_small;
use crate::marks::{Focus, marked};
use crate::outcome::Outcome;
use crate::report::{element_lines, save_png};
use crate::screen::{Screen, Seen};

/// The tag in the name of the picture after a step: the chat never asks another model to describe it.
pub(crate) const TAG: &str = "act";

/// The picture of `seen` with its numbers drawn on, stored as a file of this call, for a model that sees; else none.
pub(crate) async fn picture(s: &Screen, ctx: &ToolContext, seen: &Seen) -> Option<Value> {
    let clicked = s.take_click(ctx.bot_id);
    if !ctx.sees {
        return None;
    }
    let focus = Focus {
        clicked,
        cursor: s.backend.cursor(),
    };
    let drawn = marked(&seen.shot.frame, &seen.view.0, seen.scale, focus);
    let (bytes, ext, w, _) = shown_small(&drawn);
    if w > 0 {
        s.set_shown_scale(ctx.bot_id, f64::from(seen.shot.frame.w) / f64::from(w));
        s.note_given(ctx.bot_id, &seen.shot.frame);
    }
    save_png(ctx, &bytes, ext, TAG, false).await.ok()
}

/// The answer of one step from what it did (`o`) and the look after it.
pub(crate) async fn answer(
    s: &Screen,
    ctx: &ToolContext,
    mut o: Outcome,
    seen: &Seen,
) -> ToolOutput {
    let detail = picture(s, ctx, seen).await;
    if detail.is_some() {
        // the picture shows the numbers; the list says what each one is
        o.list = Some(element_lines(seen));
    }
    let mut out = ToolOutput::ok(o.text());
    out.is_error = o.failed();
    match detail {
        Some(d) => out.with_detail(d),
        None => out,
    }
}
