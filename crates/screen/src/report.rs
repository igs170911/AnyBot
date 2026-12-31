//! What a look at the screen tells the model: the picture as a file the chat
//! shows, what changed, and the numbered elements (FR-scr-1, FR-scr-5).

use std::fmt::Write;

use anybot_tools::{ToolContext, ToolOutput, save_picture};
use serde_json::Value;

use crate::frame::shown_small;
use crate::marks::{Focus, marked};
use crate::post_words as pw;
use crate::screen::{Screen, Seen};
use crate::table::{MAX_ELEMENTS, listed, shown_rect};
use crate::words;

/// Store the picture (`ext` is `png` or `jpg`) as a file of this call's thread and say so in a detail the chat
/// draws. Temporary (removed after a week) unless `shown`: then it stays and the chat shows it in the answer.
pub(crate) async fn save_png(
    ctx: &ToolContext,
    png: &[u8],
    ext: &str,
    tag: &str,
    shown: bool,
) -> Result<Value, String> {
    let call = ctx.call_id.replace('/', "_");
    let name = format!("screen-{call}-{tag}.{ext}");
    save_picture(ctx, png, name, shown)
        .await
        .map_err(|e| words::failed(&e))
}

/// How the screen is different from the last look, as lines for the model.
fn delta_lines(seen: &Seen, remind: bool) -> Vec<String> {
    let d = &seen.delta;
    let mut out = Vec::new();
    if d.first {
        out.push(words::FIRST_SHOT.to_owned());
        out.extend(change_lines(seen));
        return out;
    }
    if let Some((from, to)) = &d.front {
        out.push(words::front_changed(from, to));
    }
    out.extend(change_lines(seen));
    if d.same && remind {
        out.push(words::SAME_SCREEN.to_owned());
    }
    out
}

/// What came, went and changed since the last look, with numbers (at most a few of each), and a code to hand over.
pub(crate) fn change_lines(seen: &Seen) -> Vec<String> {
    let d = &seen.delta;
    let mut out = Vec::new();
    if !d.first {
        for (names, say) in [
            (&d.added, words::list_added as fn(&[String]) -> String),
            (&d.gone, words::list_gone),
            (&d.changed, words::list_changed),
        ] {
            if !names.is_empty() {
                let few: Vec<String> = names.iter().take(MAX_CHANGES).cloned().collect();
                out.push(say(&few));
            }
        }
    }
    if let Some(field) = seen.captcha {
        out.push(words::captcha_seen(field));
    }
    out
}

/// The most of each kind of change named.
const MAX_CHANGES: usize = 12;

/// The numbered elements, in the pixels of the picture the model gets.
pub(crate) fn element_lines(seen: &Seen) -> String {
    let which = seen.delta.picture.map(pw::picture_number);
    if seen.view.0.is_empty() {
        return format!("{}{}", words::NO_ELEMENTS, which.unwrap_or_default());
    }
    let list = lines_of(seen, |_| true);
    match which {
        Some(which) => format!("{list}\n{}{which}", pw::FRONT_UNREAD),
        None => list,
    }
}

/// The elements whose middle is inside the region `(x, y, w, h)` of the picture (what a zoom shows), as words for a
/// model that cannot see the enlarged picture.
pub(crate) fn elements_in(seen: &Seen, (x, y, w, h): (i64, i64, i64, i64)) -> String {
    if seen.view.0.is_empty() {
        return element_lines(seen);
    }
    let inside = |c: (i32, i32)| {
        let (cx, cy) = (i64::from(c.0), i64::from(c.1));
        cx >= x && cx < x + w && cy >= y && cy < y + h
    };
    if !seen
        .view
        .0
        .iter()
        .take(MAX_ELEMENTS)
        .filter(|e| listed(&e.el))
        .any(|e| inside(shown_rect(e.el.rect, seen.scale).center()))
    {
        return words::NO_ELEMENTS_HERE.to_owned();
    }
    lines_of(seen, inside)
}

fn lines_of(seen: &Seen, keep: impl Fn((i32, i32)) -> bool) -> String {
    let mut out = String::from(words::ELEMENTS_HEAD);
    // the elements of several programs' windows (#698): each program's under its name
    let apps: std::collections::HashSet<&str> =
        seen.view.0.iter().map(|e| e.el.app.as_str()).collect();
    let mut app = None;
    for e in seen
        .view
        .0
        .iter()
        .take(MAX_ELEMENTS)
        .filter(|e| listed(&e.el))
    {
        let r = shown_rect(e.el.rect, seen.scale);
        let (cx, cy) = r.center();
        if !keep((cx, cy)) {
            continue;
        }
        if apps.len() > 1 && app != Some(e.el.app.as_str()) {
            app = Some(e.el.app.as_str());
            let _ = write!(out, "\n— {}", e.el.app);
        }
        let name = if e.el.name.is_empty() {
            String::new()
        } else {
            format!("「{}」", e.el.name)
        };
        let _ = write!(out, "\n[{}] {}{name} ({cx},{cy})", e.n, e.el.role);
        if !e.el.states.is_empty() {
            let _ = write!(out, " [{}]", e.el.states.join(","));
        }
        if !e.el.value.is_empty() {
            let _ = write!(out, "{}「{}」", words::FIELD_VALUE, e.el.value);
        }
    }
    out
}

/// The result of an action or a look: `lines` first, then what changed, the front program and the elements, with the picture attached.
pub(crate) async fn report(
    s: &Screen,
    ctx: &ToolContext,
    seen: &Seen,
    lines: &[String],
    remind: bool,
    cursor: Option<(i32, i32)>,
    shown: bool,
) -> ToolOutput {
    // the model's picture has the numbers of the list drawn on it (#555)
    let focus = Focus {
        clicked: None,
        cursor,
    };
    let picture = marked(&seen.shot.frame, &seen.view.0, seen.scale, focus);
    let (png, ext, w, h) = shown_small(&picture);
    if w > 0 {
        s.set_shown_scale(ctx.bot_id, f64::from(seen.shot.frame.w) / f64::from(w));
        s.note_given(ctx.bot_id, &seen.shot.frame);
    }
    let mut text: Vec<String> = lines.to_vec();
    text.extend(delta_lines(seen, remind));
    let front = &seen.shot.front;
    text.push(words::header(&front.program, &front.title, w, h));
    let wins = s.backend.windows().await;
    if wins.len() > 1 {
        let items: Vec<String> = wins
            .iter()
            .take(6)
            .map(|win| {
                let mark = match (win.active, win.away) {
                    (true, _) => "*",
                    (_, true) => words::PUT_AWAY,
                    _ => "",
                };
                if win.title.is_empty() {
                    format!("{mark}{}", win.app)
                } else {
                    format!("{mark}{}「{}」", win.app, win.title)
                }
            })
            .collect();
        text.push(words::open_windows(&items));
    }
    // where the pointer is, in the same pixels as the picture the model is shown
    let scale = if w > 0 {
        f64::from(seen.shot.frame.w) / f64::from(w)
    } else {
        seen.scale
    };
    if let Some((x, y)) = cursor.filter(|_| scale > 0.0) {
        let shown = |v: i32| (f64::from(v) / scale).round() as i64;
        text.push(words::cursor_at(shown(x), shown(y)));
    }
    text.push(element_lines(seen));
    match save_png(ctx, &png, ext, "shot", shown).await {
        Ok(detail) => ToolOutput::ok(text.join("\n")).with_detail(detail),
        Err(why) => ToolOutput::error(why),
    }
}
